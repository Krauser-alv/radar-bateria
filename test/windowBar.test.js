import test from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {compileScript, parse} from '@vue/compiler-sfc'
import {createRenderer, nextTick} from 'vue'
import {setLanguage} from '../src/i18n.js'

function compileComponent(name, components = {}) {
  const filename = new URL(`../src/${name}.vue`, import.meta.url)
  const {descriptor, errors} = parse(readFileSync(filename, 'utf8'), {filename: filename.pathname})
  assert.deepEqual(errors, [])
  const compiled = compileScript(descriptor, {id: name, inlineTemplate: true}).content
  const source = compiled.replace(/(from )(['"])([^'"]+)\2/g, (_, from, quote, path) => {
    const resolved = components[path] ?? (path.startsWith('.') ? new URL(path, filename).href : import.meta.resolve(path))
    return from + JSON.stringify(resolved)
  })
  return 'data:text/javascript;base64,' + Buffer.from(source).toString('base64')
}

const {default: WindowBar} = await import(compileComponent('WindowBar', {
  './BrandMark.vue': compileComponent('BrandMark'),
  './QuickCommands.vue': compileComponent('QuickCommands'),
}))

const hostNode = (tag, text = '') => ({tag, text, props: {}, children: [], parent: null})
function remove(node) {
  if (!node.parent) return
  node.parent.children.splice(node.parent.children.indexOf(node), 1)
  node.parent = null
}
const renderer = createRenderer({
  createElement: tag => hostNode(tag),
  createText: text => hostNode('#text', text),
  createComment: text => hostNode('#comment', text),
  setText(node, text) { node.text = text },
  setElementText(node, text) {
    for (const child of [...node.children]) remove(child)
    node.text = text
  },
  parentNode: node => node.parent,
  nextSibling: node => node.parent?.children[node.parent.children.indexOf(node) + 1] ?? null,
  patchProp(node, key, previous, value) { node.props[key] = value },
  insert(node, parent, anchor) {
    remove(node)
    parent.children.splice(anchor ? parent.children.indexOf(anchor) : parent.children.length, 0, node)
    node.parent = parent
  },
  remove,
})
const descendants = node => node.children.flatMap(child => [child, ...descendants(child)])
const flush = async () => {
  await new Promise(setImmediate)
  await nextTick()
}
const windowCommand = name => 'plugin:window|' + name

function mockBridge() {
  const calls = [], callbacks = new Map(), subscriptions = new Map(), responses = new Map()
  const state = {minimized: false, maximized: false}
  let sequence = 0
  const unregister = id => {
    callbacks.delete(subscriptions.get(id)?.handler)
    subscriptions.delete(id)
  }
  const window = {
    __TAURI_INTERNALS__: {
      metadata: {currentWindow: {label: 'main'}},
      transformCallback(callback) {
        callbacks.set(++sequence, callback)
        return sequence
      },
      async invoke(command, args) {
        calls.push({command, args})
        if (responses.has(command)) {
          const respond = responses.get(command)
          responses.delete(command)
          return respond()
        }
        switch (command) {
          case 'plugin:event|listen':
            subscriptions.set(++sequence, args)
            return sequence
          case 'plugin:event|unlisten':
            return
          case 'plugin:window|is_maximized':
            return state.maximized
          case 'plugin:window|is_minimized':
            return state.minimized
          case 'plugin:window|minimize':
            state.minimized = true
            return
          case 'plugin:window|toggle_maximize':
            state.maximized = !state.maximized
            return
          case 'plugin:window|close':
            return
          default:
            throw new Error('Unexpected IPC: ' + command)
        }
      },
    },
    __TAURI_EVENT_PLUGIN_INTERNALS__: {unregisterListener: (event, id) => unregister(id)},
  }
  return {
    window, state, calls, subscriptions, callbacks,
    respondOnce: (name, respond) => responses.set(windowCommand(name), respond),
    emit(event, payload) {
      for (const [id, subscription] of subscriptions) {
        if (subscription.event === event) callbacks.get(subscription.handler)({event, id, payload})
      }
    },
    stateReads: () => calls.filter(call => /\|is_(minimized|maximized)$/.test(call.command)),
    actions: () => calls.filter(call => /^plugin:window\|/.test(call.command) && !/\|is_/.test(call.command)),
  }
}

function mount(context, locale = 'es') {
  context.mock.timers.enable({apis: ['setTimeout']})
  const bridge = mockBridge()
  const listeners = new Set()
  const document = Object.assign(new EventTarget(), {
    documentElement: {},
    addEventListener(type, listener) {
      if (type === 'visibilitychange') listeners.add(listener)
      EventTarget.prototype.addEventListener.call(this, type, listener)
    },
    removeEventListener(type, listener) {
      if (type === 'visibilitychange') listeners.delete(listener)
      EventTarget.prototype.removeEventListener.call(this, type, listener)
    },
  })
  const globals = {document, isTauri: true, window: bridge.window}
  const previous = Object.fromEntries(Object.keys(globals).map(key => [key, Object.getOwnPropertyDescriptor(globalThis, key)]))
  Object.assign(globalThis, globals)
  setLanguage(locale, locale)

  const root = hostNode('root'), errors = [], minimized = []
  const app = renderer.createApp(WindowBar, {
    onError: error => errors.push(error),
    onMinimized: value => minimized.push(value),
  })
  let mounted = false
  function unmount() {
    if (mounted) {
      app.unmount()
      mounted = false
    }
  }
  context.after(() => {
    unmount()
    for (const [key, descriptor] of Object.entries(previous)) {
      if (descriptor) Object.defineProperty(globalThis, key, descriptor)
      else delete globalThis[key]
    }
    setLanguage('es', 'es')
  })
  app.mount(root)
  mounted = true
  const controls = () => descendants(root).find(node => node.props.class === 'window-controls').children
  return {
    bridge, document, listeners, errors, minimized, unmount,
    nodes: () => descendants(root),
    titles: () => controls().map(node => node.props.title),
    labels: () => controls().map(node => node.props['aria-label']),
    async click(index) {
      controls()[index].props.onClick()
      await flush()
    },
    async runTimers() {
      context.mock.timers.tick(1000)
      await flush()
    },
  }
}

for (const [locale, labels, restore] of [
  ['es', ['Minimizar', 'Maximizar', 'Cerrar'], 'Restaurar'],
  ['en', ['Minimize', 'Maximize', 'Close'], 'Restore'],
]) {
  test(`titlebar renders once and sends the exact control IPC (${locale})`, async context => {
    const bar = mount(context, locale)
    await flush()
    const brands = bar.nodes().filter(node => node.props.class === 'window-brand')
    assert.equal(brands.length, 1)
    assert.equal(descendants(brands[0]).filter(node => node.tag === 'svg').length, 1)
    assert.equal(descendants(brands[0]).find(node => node.tag === 'span')?.text, 'Radar de Batería')
    assert.deepEqual(bar.titles(), labels)
    assert.deepEqual(bar.labels(), labels)
    assert.deepEqual(bar.bridge.actions(), [])
    assert.deepEqual(bar.minimized, [false])

    await bar.click(0)
    await bar.runTimers()
    assert.deepEqual(bar.minimized, [false, true])
    bar.bridge.state.minimized = false
    bar.bridge.emit('tauri://focus')
    await bar.runTimers()
    assert.deepEqual(bar.minimized, [false, true, false])

    await bar.click(1)
    await bar.runTimers()
    assert.deepEqual(bar.titles(), [labels[0], restore, labels[2]])
    assert.deepEqual(bar.labels(), bar.titles())
    await bar.click(1)
    await bar.runTimers()
    assert.deepEqual(bar.titles(), labels)
    assert.deepEqual(bar.labels(), labels)

    const readsBeforeClose = bar.bridge.stateReads().length
    await bar.click(2)
    await bar.runTimers()
    assert.equal(bar.bridge.stateReads().length, readsBeforeClose)
    assert.deepEqual(bar.bridge.actions(), ['minimize', 'toggle_maximize', 'toggle_maximize', 'close']
      .map(name => ({command: windowCommand(name), args: {label: 'main'}})))
    assert.deepEqual(bar.errors, [])
  })
}

test('a slow state response cannot override a newer resize or focus observation', async context => {
  const bar = mount(context)
  await flush()
  const initialReads = bar.bridge.stateReads().length
  const stale = Promise.withResolvers()
  bar.bridge.respondOnce('is_maximized', () => stale.promise)
  bar.bridge.emit('tauri://resize', {width: 800, height: 600})
  await bar.runTimers()
  assert.equal(bar.bridge.stateReads().length, initialReads + 2)

  Object.assign(bar.bridge.state, {maximized: true, minimized: true})
  bar.bridge.emit('tauri://resize', {width: 1120, height: 780})
  bar.bridge.emit('tauri://focus')
  await bar.runTimers()
  assert.equal(bar.bridge.stateReads().length, initialReads + 4)
  assert.equal(bar.titles()[1], 'Restaurar')
  assert.deepEqual(bar.minimized, [false, true])

  stale.resolve(false)
  await flush()
  assert.equal(bar.titles()[1], 'Restaurar')
  assert.deepEqual(bar.minimized, [false, true])
  assert.deepEqual(bar.errors, [])
})

test('unmount removes subscriptions and cancels a pending visibility refresh', async context => {
  const bar = mount(context)
  await flush()
  assert.equal(bar.listeners.size, 2)
  const listeners = [...bar.bridge.subscriptions].map(([eventId, {event}]) => ({event, eventId}))
  assert.deepEqual(listeners.map(listener => listener.event), ['tauri://resize', 'tauri://focus', 'tauri://blur'])
  bar.document.dispatchEvent(new Event('visibilitychange'))
  await bar.runTimers()
  assert.equal(bar.bridge.stateReads().length, 4)

  bar.document.dispatchEvent(new Event('visibilitychange'))
  bar.unmount()
  await bar.runTimers()
  assert.equal(bar.listeners.size, 0)
  assert.equal(bar.bridge.subscriptions.size, 0)
  assert.equal(bar.bridge.callbacks.size, 0)
  assert.deepEqual(bar.bridge.calls.filter(call => call.command === 'plugin:event|unlisten').map(call => call.args), listeners)
  assert.equal(bar.bridge.stateReads().length, 4)
})

test('reports IPC failures while mounted and ignores late failures after unmount', async context => {
  const bar = mount(context)
  await flush()
  const actionError = new Error('minimize rejected')
  bar.bridge.respondOnce('minimize', () => { throw actionError })
  await bar.click(0)
  await bar.runTimers()
  assert.deepEqual(bar.errors, [actionError])
  assert.deepEqual(bar.minimized, [false])
  assert.deepEqual(bar.bridge.actions(), [{command: windowCommand('minimize'), args: {label: 'main'}}])
  assert.equal(bar.bridge.stateReads().length, 2)

  const readError = new Error('window state unavailable')
  bar.bridge.respondOnce('is_maximized', () => { throw readError })
  bar.document.dispatchEvent(new Event('visibilitychange'))
  await bar.runTimers()
  assert.deepEqual(bar.errors, [actionError, readError])

  const late = Promise.withResolvers()
  bar.bridge.respondOnce('is_maximized', () => late.promise)
  bar.bridge.emit('tauri://focus')
  await bar.runTimers()
  assert.equal(bar.bridge.stateReads().length, 6)
  bar.unmount()

  late.reject(new Error('window disposed'))
  await flush()
  assert.deepEqual(bar.errors, [actionError, readError])
  assert.deepEqual(bar.minimized, [false])
})
