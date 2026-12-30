import test from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {compileScript, parse} from '@vue/compiler-sfc'
import {createRenderer, createSSRApp, nextTick} from 'vue'
import {renderToString} from '@vue/server-renderer'
import {setLanguage} from '../src/i18n.js'

const filename = new URL('../src/QuickCommands.vue', import.meta.url)
const {descriptor, errors} = parse(readFileSync(filename, 'utf8'))
assert.deepEqual(errors, [])
const compiled = compileScript(descriptor, {id: 'quick-commands-test', inlineTemplate: true}).content
const source = compiled.replace(/(from )(['"])([^'"]+)\2/g, (_, from, quote, path) => {
  const resolved = path.startsWith('.') ? new URL(path, filename).href : import.meta.resolve(path)
  return from + JSON.stringify(resolved)
})
const {default: QuickCommands} = await import('data:text/javascript;base64,' + Buffer.from(source).toString('base64'))

class HostNode extends EventTarget {
  constructor(tag, text = '') {
    super()
    this.tag = tag
    this.text = text
    this.props = {}
    this.children = []
    this.parent = null
  }

  querySelector(selector) {
    assert.equal(selector, '[aria-selected="true"]')
    return descendants(this).find(node => String(node.props['aria-selected']) === 'true') ?? null
  }
  scrollIntoView(options) { this.scrollOptions = options }
  closest() { return null }
  focus() { document.activeElement = this }
  showModal() { this.open = true }
  close() { this.open = false }
}

function remove(node) {
  if (!node.parent) return
  node.parent.children.splice(node.parent.children.indexOf(node), 1)
  node.parent = null
}

const renderer = createRenderer({
  createElement: tag => new HostNode(tag),
  createText: text => new HostNode('#text', text),
  createComment: text => new HostNode('#comment', text),
  setText(node, text) { node.text = text },
  setElementText(node, text) {
    for (const child of [...node.children]) remove(child)
    node.text = text
  },
  parentNode: node => node.parent,
  nextSibling: node => node.parent?.children[node.parent.children.indexOf(node) + 1] ?? null,
  patchProp(node, key, previous, value) {
    node.props[key] = value
    if (!/^on[A-Z]/.test(key) || key.startsWith('onUpdate:')) return
    const event = key.slice(2).toLowerCase()
    const listeners = value => Array.isArray(value) ? value : value ? [value] : []
    for (const listener of listeners(previous)) node.removeEventListener(event, listener)
    for (const listener of listeners(value)) node.addEventListener(event, listener)
  },
  insert(node, parent, anchor) {
    remove(node)
    parent.children.splice(anchor ? parent.children.indexOf(anchor) : parent.children.length, 0, node)
    node.parent = parent
  },
  remove,
})

function descendants(node) {
  return node.children.flatMap(child => [child, ...descendants(child)])
}

function mountCommands(context, props, locale) {
  const root = new HostNode('root')
  const previousDocument = globalThis.document
  const doc = Object.assign(new EventTarget(), {
    documentElement: {}, body: root, activeElement: root,
    querySelector: () => descendants(root).find(node => node.tag === 'dialog' && node.open),
  })
  globalThis.document = doc
  setLanguage(locale, locale)
  const app = renderer.createApp(QuickCommands, props)
  context.after(() => {
    app.unmount()
    if (previousDocument === undefined) delete globalThis.document
    else globalThis.document = previousDocument
    setLanguage('es', 'es')
  })
  app.mount(root)
  return {
    find: key => descendants(root).find(node => node.props.role === key),
    options: () => descendants(root).filter(node => node.props.role === 'option'),
    dialog: doc.querySelector,
    trigger: descendants(root).find(node => node.props.class === 'command-trigger'),
  }
}

async function search(input, value) {
  input.value = value
  input.dispatchEvent(new Event('input'))
  await nextTick()
}

async function enter(input) {
  const event = Object.assign(new Event('keydown', {cancelable: true}), {key: 'Enter'})
  input.dispatchEvent(event)
  assert.equal(event.defaultPrevented, true)
  await nextTick()
}
async function render(component, props) {
  return renderToString(createSSRApp(component, props))
}

function device(name) {
  return {
    id: 'demo:' + name,
    name,
    category: 'headset',
    source: 'ble',
    connection: 'bluetooth_le',
    level: {percent: 80},
    charging: false,
    at: Date.now() / 1000,
  }
}

/* ---------- tests ---------- */

test('renders command trigger button with correct ARIA attributes', async () => {
  const html = await render(QuickCommands, {
    devices: [device('G733'), device('Mouse')],
    deviceName: d => d.alias || d.name,
  })
  assert.ok(html.includes('command-trigger'))
  assert.ok(html.includes('aria-haspopup="dialog"'))
  assert.ok(html.includes('aria-expanded="false"'))
})

for (const [locale, prompt, tracked, health, empty] of [
  ['es', 'Buscar o ir a…', 'En seguimiento', 'Salud de batería', 'Sin resultados'],
  ['en', 'Search or go to…', 'Tracked devices', 'Battery health', 'No results'],
]) {
  test(`searches reordered alias words and navigates only for a result (${locale})`, async context => {
    const alias = 'Micrófono Ázul Estudio'
    const target = {...device('USB peripheral'), alias}
    const other = {...device('Second USB peripheral'), alias: 'Micrófono Rojo Estudio'}
    const navigations = []
    const commands = mountCommands(context, {
      devices: [other, target],
      deviceName: device => device.alias,
      onNavigate: (...args) => navigations.push(args),
    }, locale)

    commands.trigger.focus()
    commands.trigger.dispatchEvent(new Event('click'))
    await nextTick()
    assert.equal(commands.dialog()?.open, true)
    const input = commands.find('combobox')
    assert.equal(document.activeElement, input)
    assert.equal(input.props['aria-label'], prompt)

    await search(input, 'esTUDIO aZuL MICROFONO')
    const options = commands.options()
    assert.equal(options.length, 1)
    const [option] = options
    assert.equal(option.children.find(node => node.tag === 'span')?.text, alias)
    assert.equal(option.children.find(node => node.tag === 'small')?.text, health)
    assert.equal(option.parent.props['aria-label'], tracked)
    assert.equal(input.props['aria-activedescendant'], option.props.id)

    await search(input, 'zzzz unknown peripheral')
    assert.equal(commands.options().length, 0)
    assert.equal(commands.find('status')?.text, empty)
    await enter(input)
    assert.deepEqual(navigations, [])
    assert.equal(commands.dialog()?.open, true)

    await search(input, 'MICROFONO ESTUDIO AZUL')
    await enter(input)
    assert.deepEqual(navigations, [['health', target.id]])
    assert.equal(commands.dialog(), undefined)
    assert.equal(document.activeElement, commands.trigger)
  })
}
for (const [locale, query, label, groupContext, navigate] of [
  ['es', 'intervalo', 'Intervalo de actualización', 'Inicio y vigilancia', ['monitoring', undefined, 'setting-interval']],
  ['en', 'threshold', 'Alert threshold', 'Notifications', ['notifications', undefined, 'setting-threshold']],
]) {
  test(`settings search opens the category and focuses the control with the keyboard (${locale})`, async context => {
    const navigations = []
    const commands = mountCommands(context, {
      devices: [],
      deviceName: device => device.name,
      native: true,
      linux: false,
      onNavigate: (...args) => navigations.push(args),
    }, locale)

    commands.trigger.focus()
    commands.trigger.dispatchEvent(new Event('click'))
    await nextTick()
    const input = commands.find('combobox')
    await search(input, query)
    const options = commands.options()
    const option = options.find(node => node.children.find(child => child.tag === 'span')?.text === label)
    assert.ok(option, 'matching setting for ' + query)
    assert.equal(option.children.find(node => node.tag === 'small')?.text, groupContext)

    const index = Number(option.props.id.split('-').pop())
    for (let step = 0; step < index; step++) {
      const down = Object.assign(new Event('keydown', {cancelable: true}), {key: 'ArrowDown'})
      input.dispatchEvent(down)
      assert.equal(down.defaultPrevented, true)
      await nextTick()
    }
    assert.equal(input.props['aria-activedescendant'], option.props.id)
    await enter(input)
    assert.deepEqual(navigations, [navigate])
  })
}

test('component renders without errors when device list empty', async () => {
  const html = await render(QuickCommands, {
    devices: [],
    deviceName: d => d.name,
  })
  assert.ok(html.includes('command-trigger'))
  assert.ok(!html.includes('command-dialog'))
})

test('component renders trigger with icon and shortcut badge', async () => {
  const html = await render(QuickCommands, {
    devices: [device('G733')],
    deviceName: d => d.name,
  })
  assert.ok(html.includes('<svg'))
  assert.ok(html.includes('Ctrl K'))
})

for (const [locale, storage, settings, empty] of [
  ['es', 'Datos y almacenamiento', 'Datos y almacenamiento', 'Sin resultados'],
  ['en', 'Data and storage', 'Data and storage', 'No results'],
]) {
  for (const native of [false, true]) {
    test(`data navigation respects the environment (${locale}, native=${native})`, async context => {
      const navigations = []
      const commands = mountCommands(context, {
        devices: [],
        native,
        onNavigate: (...args) => navigations.push(args),
      }, locale)

      commands.trigger.focus()
      commands.trigger.dispatchEvent(new Event('click'))
      await nextTick()
      assert.equal(commands.dialog()?.open, true)
      const input = commands.find('combobox')
      const storageOptions = () => commands.options().filter(option =>
        option.children.find(node => node.tag === 'span')?.text === storage)
      assert.equal(storageOptions().length, native ? 1 : 0)

      await search(input, storage)
      const options = commands.options()
      assert.equal(options.length, native ? 1 : 0)
      if (native) {
        assert.equal(options[0], storageOptions()[0])
        assert.equal(options[0].children.find(node => node.tag === 'small')?.text, settings)
        await enter(input)
        assert.deepEqual(navigations, [['data', undefined, 'setting-history']])
        assert.equal(commands.dialog(), undefined)
        assert.equal(document.activeElement, commands.trigger)
      } else {
        assert.equal(commands.find('status')?.text, empty)
        await enter(input)
        assert.deepEqual(navigations, [])
        assert.equal(commands.dialog()?.open, true)
        assert.equal(document.activeElement, input)
      }
    })
  }
}
