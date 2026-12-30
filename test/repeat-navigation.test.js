import test from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {compileScript, parse} from '@vue/compiler-sfc'
import {createRenderer, h, nextTick, shallowRef} from 'vue'
import {setLanguage} from '../src/i18n.js'

function compile(name, overrides = {}) {
  const filename = new URL(`../src/${name}.vue`, import.meta.url)
  const {descriptor, errors} = parse(readFileSync(filename, 'utf8'))
  assert.deepEqual(errors, [])
  const source = compileScript(descriptor, {id: name, inlineTemplate: true}).content
    .replace(/^import ['"][^'"]+\.css['"]\r?\n/gm, '')
    .replace(/(from )(['"])([^'"]+)\2/g, (_, from, quote, path) => {
      const resolved = overrides[path] ?? (path.startsWith('.') ? new URL(path, filename).href : import.meta.resolve(path))
      return from + JSON.stringify(resolved)
    })
  return 'data:text/javascript;base64,' + Buffer.from(source).toString('base64')
}

const card = compile('BatteryHealthCard', {
  './DeviceIcon.vue': 'data:text/javascript,export default {render(){return null}}',
})
const {default: BatteryHealthView} = await import(compile('BatteryHealthView', {'./BatteryHealthCard.vue': card}))
const {default: History} = await import(compile('History'))

class HostNode extends EventTarget {
  constructor(tag, text = '') {
    super()
    this.tag = tag
    this.text = text
    this.parent = null
    this.children = []
    this.props = {}
    this.selected = false
  }
  get options() { return descendants(this).filter(node => node.tag === 'option') }
  get selectedIndex() { return this.options.findIndex(option => option.selected) }
  set selectedIndex(index) { this.options.forEach((option, i) => {option.selected = i === index}) }
  get multiple() { return false }
  get value() { return this.tag === 'select' ? String(this.options[this.selectedIndex]?.value ?? '') : this._value ?? '' }
  set value(value) {
    if(this.tag === 'select') this.selectedIndex = this.options.findIndex(option => String(option.value) === String(value))
    else this._value = value
  }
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
    for(const child of [...node.children]) remove(child)
    node.text = text
  },
  parentNode: node => node.parent,
  nextSibling: node => node.parent?.children[node.parent.children.indexOf(node) + 1] ?? null,
  patchProp(node, key, previous, value) {
    node.props[key] = value
    if(key === 'value') node.value = value
    if(key === 'open') node.open = value
    if(!/^on[A-Z]/.test(key) || key.startsWith('onUpdate:')) return
    const event = key.slice(2).toLowerCase()
    const handlers = value => Array.isArray(value) ? value : value ? [value] : []
    for(const handler of handlers(previous)) node.removeEventListener(event, handler)
    for(const handler of handlers(value)) node.addEventListener(event, handler)
  },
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

function mount(context, component, initialProps, invoke) {
  const previousWindow = globalThis.window
  const previousDocument = globalThis.document
  globalThis.window = {__TAURI_INTERNALS__: {invoke}}
  globalThis.document = {documentElement: {}, activeElement: null}
  setLanguage('es', 'es')
  const root = new HostNode('root'), props = shallowRef(initialProps)
  const app = renderer.createApp({render: () => h(component, props.value)})
  context.after(() => {
    app.unmount()
    if(previousWindow === undefined) delete globalThis.window
    else globalThis.window = previousWindow
    if(previousDocument === undefined) delete globalThis.document
    else globalThis.document = previousDocument
  })
  app.mount(root)
  return {
    nodes: () => descendants(root),
    async update(values) { props.value = {...props.value, ...values}; await flush() },
  }
}

function peripheral(id, name, percent = 70) {
  return {id, name, source: 'ble', charge: {percent}, charging: false, stale: false, manual: false,
    metadata: {}, trends: {valid_sessions: 0, observed_seconds: 0, confidence: 'collecting'}}
}
const data = (peripherals, batteries = []) => ({
  peripherals, batteries, history_available: true, history_enabled: true, incomplete: false,
})
const detailsFor = (view, name) => view.nodes().find(node => node.tag === 'details' &&
  descendants(node).some(child => child.tag === 'strong' && child.text === name))
async function closeCard(card) {
  card.open = false
  card.dispatchEvent(new Event('toggle'))
  await flush()
  assert.equal(card.props.open, false)
}

test('explicit Salud navigation opens the selected existing card without a new request or losing manual state', async context => {
  let readings = data([peripheral('a', 'Auriculares'), peripheral('b', 'Ratón')])
  const calls = []
  const view = mount(context, BatteryHealthView, {native: true, visible: true,
    device: 'a', navigationRequest: 1, revision: 1, powerRevision: 1, readings: '', prefs: () => ({})},
    async (command) => {
      calls.push(command)
      assert.equal(command, 'battery_health')
      return readings
    })
  await flush()
  const headphones = detailsFor(view, 'Auriculares'), mouse = detailsFor(view, 'Ratón')
  assert.equal(headphones.props.open, true)
  assert.equal(mouse.props.open, false)
  await closeCard(headphones)

  await view.update({device: 'b', navigationRequest: 2})
  assert.equal(detailsFor(view, 'Ratón'), mouse)
  assert.equal(mouse.props.open, true)
  assert.equal(headphones.props.open, false)
  assert.deepEqual(calls, ['battery_health'])

  await closeCard(mouse)
  readings = data([peripheral('a', 'Auriculares'), peripheral('b', 'Ratón', 60)])
  await view.update({revision: 2})
  assert.equal(detailsFor(view, 'Ratón'), mouse)
  assert.equal(mouse.props.open, false, 'A normal snapshot must not reopen the card')
  assert.equal(calls.length, 2)

  await view.update({navigationRequest: 3})
  assert.equal(mouse.props.open, true, 'Choosing the same peripheral again must reopen it')
  assert.equal(headphones.props.open, false)

  // The browser may not yet have delivered toggle after closing the details.
  mouse.open = false
  await view.update({navigationRequest: 4})
  assert.equal(mouse.open, true)
  mouse.dispatchEvent(new Event('toggle'))
  await flush()
  assert.equal(mouse.props.open, true)
  assert.equal(calls.length, 2)
})

test('explicit Historial navigation restores default filters even when original props did not change', async context => {
  const calls = []
  const view = mount(context, History, {native: true, visible: true, enabled: true,
    initialDevice: '', initialDays: 30, revision: 1, navigationRequest: 1, onError: error => {throw error}},
    async (command, args) => {
      assert.equal(command, 'history_view')
      calls.push(args)
      return {devices: [['a', 'Auriculares']], points: [], sessions: 0, hours: 0, total_points: 0}
    })
  await flush()
  const controls = () => view.nodes().filter(node => node.tag === 'select')
  assert.deepEqual(calls, [{device: null, days: 30}])
  const [device, days] = controls()
  device.value = 'a'
  device.dispatchEvent(new Event('change'))
  days.value = '90'
  days.dispatchEvent(new Event('change'))
  await flush()
  assert.deepEqual(calls.at(-1), {device: 'a', days: 90})

  await view.update({revision: 2})
  assert.deepEqual(calls.at(-1), {device: 'a', days: 90})
  assert.equal(device.value, 'a')
  assert.equal(days.value, '90')

  const beforeReset = calls.length
  await view.update({navigationRequest: 2, revision: 3})
  assert.deepEqual(controls(), [device, days], 'Do not remount the filters')
  assert.equal(device.value, '')
  assert.equal(days.value, '30')
  assert.deepEqual(calls.slice(beforeReset), [{device: null, days: 30}])

  await view.update({navigationRequest: 3})
  assert.deepEqual(calls.slice(beforeReset), [{device: null, days: 30}], 'Same filters need no duplicate query')
})
