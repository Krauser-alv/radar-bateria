import test, {before, after} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {fileURLToPath} from 'node:url'
import {createServer} from 'vite'
import vue from '@vitejs/plugin-vue'
import {createSSRApp} from 'vue'
import {renderToString} from '@vue/server-renderer'
import {defaults} from '../src/model.js'

const root = fileURLToPath(new URL('..', import.meta.url))
let server, i18n, NavigationBar, SettingsView

before(async () => {
  server = await createServer({
    root,
    configFile: false,
    appType: 'custom',
    logLevel: 'silent',
    plugins: [vue()],
    server: {middlewareMode: true},
  })
  i18n = await server.ssrLoadModule('/src/i18n.js')
  NavigationBar = (await server.ssrLoadModule('/src/NavigationBar.vue')).default
  SettingsView = (await server.ssrLoadModule('/src/SettingsView.vue')).default
})

after(async () => {
  await server.close()
})

function render(component, props) {
  return renderToString(createSSRApp(component, props))
}

function count(html, pattern) {
  return [...html.matchAll(pattern)].length
}

const icons = {
  devices: {template: '<span data-icon="devices"/>'},
  discover: {template: '<span data-icon="discover"/>'},
  health: {template: '<span data-icon="health"/>'},
  settings: {template: '<span data-icon="settings"/>'},
}

function items(language = 'es') {
  const labels = language === 'en'
    ? ['Devices', 'Add', 'Health', 'Settings']
    : ['Dispositivos', 'Añadir', 'Salud', 'Ajustes']
  return ['devices', 'discover', 'health', 'settings'].map((id, index) => [id, labels[index], icons[id]])
}

function navProps(overrides = {}) {
  const base = defaults()
  return {
    navigation: 'dock',
    expanded: false,
    items: items('es'),
    active: 'devices',
    pending: 2,
    devices: [],
    name: device => device.alias || device.name,
    appearance: base.appearance,
    profile: base.profiles[0],
    ...overrides,
  }
}

function device(overrides = {}) {
  return {
    id: 'demo:device',
    name: 'Periférico sintético',
    category: 'headset',
    source: 'ble',
    connection: 'bluetooth_le',
    level: {percent: 80},
    charging: false,
    ...overrides,
  }
}

test('navigation defaults use the dock and keep the rail collapsed', () => {
  const base = defaults()
  assert.equal(base.navigation, 'dock')
  assert.equal(base.rail_expanded, false)
})

test('dock renders one semantic nav with four direct buttons, active state and a plain pending count', async () => {
  i18n.setLanguage('es', 'es')
  const html = await render(NavigationBar, navProps({active: 'health'}))
  assert.equal(count(html, /<nav\b/g), 1)
  assert.ok(html.includes('class="sidebar navigation-dock"'))
  assert.equal(count(html, /class="[^"]*nav-button\b/g), 4)
  assert.ok(!html.includes('sidebar-brand'))
  assert.ok(!html.includes('rail-devices'))
  const order = [...html.matchAll(/<button[^>]*class="[^"]*nav-button\b[^>]*>[\s\S]*?<span class="nav-label">([^<]+)<\/span>/g)].map(m => m[1])
  assert.deepEqual(order.slice(0, 4), ['Dispositivos', 'Añadir', 'Salud', 'Ajustes'])
  const healthButton = html.match(/<button[^>]*aria-label="Salud"[\s\S]*?<\/button>/)?.[0] || ''
  assert.ok(healthButton.includes('aria-current="page"'))
  const devicesButton = html.match(/<button[^>]*aria-label="Dispositivos"[\s\S]*?<\/button>/)?.[0] || ''
  assert.ok(!devicesButton.includes('aria-current'))
  assert.ok(html.includes('class="nav-count" aria-label="2 dispositivos por añadir">2</span>'))
  assert.ok(html.includes('class="appearance-shortcut"'))
  assert.ok(!html.includes('id="appearance-popover"'))
  assert.ok(!html.includes('rail-tooltip'))
  const wideCount = await render(NavigationBar, navProps({pending: 12}))
  assert.ok(wideCount.includes('class="nav-count" aria-label="12 dispositivos por añadir">12</span>'))
  assert.ok(wideCount.includes('aria-label="Añadir · 12 dispositivos por añadir"'))

  try {
    i18n.setLanguage('en', 'en')
    const en = await render(NavigationBar, navProps({items: items('en'), active: 'discover'}))
    const enOrder = [...en.matchAll(/<button[^>]*class="[^"]*nav-button\b[^>]*>[\s\S]*?<span class="nav-label">([^<]+)<\/span>/g)].map(m => m[1])
    assert.deepEqual(enOrder.slice(0, 4), ['Devices', 'Add', 'Health', 'Settings'])
    assert.ok(en.includes('class="nav-count" aria-label="2 devices to add">2</span>'))
    const addButton = en.match(/<button[^>]*aria-label="Add · 2 devices to add"[\s\S]*?<\/button>/)?.[0] || ''
    assert.ok(addButton.includes('aria-current="page"'))
  } finally {
    i18n.setLanguage('es', 'es')
  }
})

test('dock never reads or resolves tracked device entries', async () => {
  const devices = new Proxy([device()], {
    get(target, key, receiver) {
      assert.ok(!['filter', 'map', 'length', '0', Symbol.iterator].includes(key), String(key))
      return Reflect.get(target, key, receiver)
    },
  })
  const html = await render(NavigationBar, navProps({
    devices,
    name: () => assert.fail('Dock resolved a tracked device name'),
  }))
  assert.ok(!html.includes('class="rail-devices"'))
})

test('rail lists tracked peripherals with real progress rings and keeps expand and theme controls', async () => {
  i18n.setLanguage('es', 'es')
  const devices = [
    device({id: 'demo:good', name: 'Nombre del hardware', alias: 'Bueno', level: {percent: 80}}),
    device({id: 'demo:low', name: 'Bajo', level: {percent: 35}}),
    device({id: 'demo:crit', name: 'Crítico', level: {percent: 15}}),
    device({id: 'demo:tier', name: 'Mando', category: 'controller', level: {tier: 1}}),
    device({id: 'demo:charge', name: 'Cargando', level: {percent: 50}, charging: true}),
    device({id: 'demo:off', name: 'Fuera de línea', offline: true, level: {percent: 42}}),
    device({id: 'demo:unknown', name: 'Conectado sin datos', level: 'unknown'}),
    device({id: 'demo:internal', name: 'Batería interna', category: 'internal', level: {percent: 90}}),
  ]
  const collapsed = await render(NavigationBar, navProps({navigation: 'rail', expanded: false, devices, active: 'devices'}))
  assert.ok(collapsed.includes('class="sidebar navigation-rail"'))
  assert.equal(count(collapsed, /class="[^"]*nav-button\b/g), 4)
  assert.ok(collapsed.includes('class="rail-devices"'))
  assert.ok(collapsed.includes('aria-label="En seguimiento"'))
  assert.equal(count(collapsed, /class="rail-device"/g), 7)
  assert.ok(!collapsed.includes('Batería interna'))
  assert.ok(!collapsed.includes('Nombre del hardware'))
  const deviceNames = [...collapsed.matchAll(/class="rail-device-text"><strong>([^<]+)<\/strong>/g)].map(match => match[1])
  assert.deepEqual(deviceNames, ['Bueno', 'Bajo', 'Crítico', 'Mando', 'Cargando', 'Fuera de línea', 'Conectado sin datos'])
  assert.ok(collapsed.includes('data-tone="good"'))
  assert.ok(collapsed.includes('data-tone="low"'))
  assert.ok(collapsed.includes('data-tone="critical"'))
  assert.ok(collapsed.includes('data-tone="charge"'))
  assert.equal(count(collapsed, /data-tone="unknown"/g), 2)
  assert.ok(collapsed.includes('stroke-dasharray="80 100"'))
  assert.ok(collapsed.includes('stroke-dasharray="35 100"'))
  assert.ok(collapsed.includes('stroke-dasharray="15 100"'))
  assert.ok(collapsed.includes('stroke-dasharray="0 100"'))
  assert.ok(collapsed.includes('aria-label="Bueno · 80 %"'))
  assert.ok(collapsed.includes('aria-label="Bajo · 35 %"'))
  assert.ok(collapsed.includes('aria-label="Mando · Baja"'))
  assert.ok(collapsed.includes('aria-label="Fuera de línea · Desconectado"'))
  assert.ok(collapsed.includes('data-tooltip="Fuera de línea · Desconectado"'))
  assert.ok(collapsed.includes('aria-label="Conectado sin datos · Sin lectura"'))
  assert.ok(collapsed.includes('data-tooltip="Bueno · 80 %"'))
  assert.ok(!collapsed.includes('42 %'))
  assert.ok(collapsed.includes('aria-label="Expandir riel"'))
  assert.ok(collapsed.includes('class="appearance-shortcut"'))
  assert.ok(!collapsed.includes('rail-expanded'))
  assert.ok(!collapsed.includes('NaN'))
  assert.ok(!collapsed.includes('undefined'))

  const expanded = await render(NavigationBar, navProps({navigation: 'rail', expanded: true, devices: [devices[0], devices[5], devices[6]]}))
  assert.ok(expanded.includes('rail-expanded'))
  assert.ok(expanded.includes('aria-label="Contraer riel"'))
  assert.ok(expanded.includes('class="rail-device-text"'))
  assert.ok(expanded.includes('<strong>Bueno</strong>'))
  assert.ok(expanded.includes('<small>80 %</small>'))
  assert.ok(expanded.includes('<strong>Fuera de línea</strong>'))
  assert.ok(expanded.includes('<small>Desconectado</small>'))
  assert.ok(expanded.includes('<strong>Conectado sin datos</strong>'))
  assert.ok(expanded.includes('<small>Sin lectura</small>'))
  assert.ok(!expanded.includes('42 %'))

  try {
    i18n.setLanguage('en', 'en')
    const enRail = await render(NavigationBar, navProps({items: items('en'), navigation: 'rail', devices: [devices[5], devices[6]]}))
    assert.ok(enRail.includes('aria-label="Fuera de línea · Disconnected"'))
    assert.ok(enRail.includes('aria-label="Conectado sin datos · No reading"'))
    assert.ok(!enRail.includes('42 %'))
  } finally {
    i18n.setLanguage('es', 'es')
  }

  const emptyRail = await render(NavigationBar, navProps({navigation: 'rail', devices: []}))
  assert.ok(!emptyRail.includes('class="rail-devices"'))
  assert.ok(emptyRail.includes('aria-label="Expandir riel"'))
})

test('settings appearance offers dock and rail cards with one live pressed option', async () => {
  i18n.setLanguage('es', 'es')
  const base = defaults()
  const snapshot = {
    devices: [], known_devices: [], discovery: [], overlay_devices: [], overlay_readable: [],
    rows: [], screens: [], mics: {}, notices: [], searching: false, reduce_transparency: false,
    diagnostic: {platform: 'win32', version: '1.3.0', data_path: 'C:/synthetic', sqlite: true},
    hud_capabilities: {floating: true, transparency: true, click_through: true, positioning: true, multi_monitor: true, global_shortcut: true, fullscreen_detection: true, drag: true, compact: false},
  }
  const props = {
    settings: base, profile: base.profiles[0], snapshot, selectableDevices: [],
    ready: true, native: true, searching: false, diagnostic: false,
    prefs: () => ({}), action: () => {}, flush: () => {}, reload: () => {}, visible: false,
    category: 'appearance', placementKey: 'group', shortcutDraft: base.shortcut,
  }
  const dock = await render(SettingsView, props)
  assert.ok(dock.includes('id="setting-navigation" class="navigation-choices"'))
  assert.ok(!dock.includes('class="card settings-card navigation-choices"'))
  assert.ok(dock.includes('Estilo de navegación'))
  assert.equal(count(dock, /class="navigation-choice"/g), 2)
  const firstChoice = dock.match(/<button[^>]*class="navigation-choice"[\s\S]*?<\/button>/)?.[0] || ''
  assert.ok(firstChoice.indexOf('class="nav-wireframe"') < firstChoice.indexOf('<strong>'))
  assert.ok(firstChoice.indexOf('<strong>') < firstChoice.indexOf('<small>'))
  const dockButton = dock.match(/<button[^>]*data-kind="dock"[^>]*>/)?.[0] || ''
  const railButton = dock.match(/<button[^>]*data-kind="rail"[^>]*>/)?.[0] || ''
  assert.ok(dockButton.includes('aria-pressed="true"'))
  assert.ok(railButton.includes('aria-pressed="false"'))
  assert.ok(dock.includes('Dock flotante'))
  assert.ok(dock.includes('Riel delgado'))
  assert.ok(dock.includes('class="nav-wireframe"'))

  const railProps = {...props, settings: {...base, navigation: 'rail', rail_expanded: true, profiles: base.profiles}}
  const rail = await render(SettingsView, railProps)
  const railPressed = rail.match(/<button[^>]*data-kind="rail"[^>]*>/)?.[0] || ''
  const dockUnpressed = rail.match(/<button[^>]*data-kind="dock"[^>]*>/)?.[0] || ''
  assert.ok(railPressed.includes('aria-pressed="true"'))
  assert.ok(dockUnpressed.includes('aria-pressed="false"'))
  assert.ok(rail.includes('Riel delgado'))
  assert.ok(!rail.includes('undefined'))

  try {
    i18n.setLanguage('en', 'en')
    const en = await render(SettingsView, props)
    assert.ok(en.includes('Navigation style'))
    assert.ok(en.includes('Floating dock'))
    assert.ok(en.includes('Thin rail'))
  } finally {
    i18n.setLanguage('es', 'es')
  }
})

test('app wiring uses one navigate function, the WindowBar contract and live navigation attributes', () => {
  const app = readFileSync(new URL('../src/App.vue', import.meta.url), 'utf8')
  const bar = app.match(/<WindowBar\b[^>]*\/>/)?.[0] || ''
  assert.ok(bar.startsWith('<WindowBar ') && bar.endsWith('/>'))
  for (const attr of [':icon="appearance.icon"', ':devices="shownDevices"', ':device-name="name"', '@navigate="navigate"', '@error="report"', '@minimized="minimized=$event"']) {
    assert.equal(bar.split(attr).length - 1, 1, attr)
  }
  assert.equal(count(app, /<WindowBar\b/g), 1)
  assert.ok(app.includes("function navigate(id,deviceId='',settingId='')"))
  for (const route of ['devices', 'discover', 'health', 'settings', 'history', 'appearance', 'indicator', 'notifications', 'monitoring', 'data', 'support']) {
    assert.ok(app.includes("'" + route + "'"), route)
  }
  assert.ok(app.includes(":data-navigation=\"settings.navigation==='rail'?'rail':'dock'\""))
  assert.ok(app.includes(":data-rail-expanded=\"settings.rail_expanded?'true':'false'\""))
  const navigation = app.match(/<NavigationBar\b[^>]*\/>/)?.[0] || ''
  assert.ok(navigation.includes(`:devices="settings.navigation==='rail'?shownDevices:undefined"`))
  assert.equal(count(app, /<aside\b/g), 0)
  assert.equal(count(app, /<main class="workspace"/g), 1)
  assert.ok(app.includes('settings.rail_expanded=!settings.rail_expanded'))
  assert.ok(!app.includes('sidebar-brand'))
  const nav = readFileSync(new URL('../src/NavigationBar.vue', import.meta.url), 'utf8')
  assert.equal(count(nav, /<nav\b/g), 1)
  assert.equal(count(nav, /<aside\b/g), 1)
  assert.ok(nav.includes('class="sidebar"'))
  assert.ok(nav.includes('class="appearance-shortcut"'))
  assert.ok(nav.includes('class="appearance-popover"'))
  assert.ok(nav.includes('v-for="[id,title,icon] in items"'))
  assert.ok(nav.includes("emit('navigate','health',device.id)"))
  assert.ok(nav.includes("watch([()=>props.navigation,()=>props.expanded,()=>props.active],()=>hideTooltip())"))
  assert.ok(nav.includes("@click=\"hideTooltip();emit('navigate',id)\""))
  assert.ok(nav.includes("@click=\"hideTooltip();emit('navigate','health',device.id)\""))
  assert.ok(nav.includes("device.offline?t('navigation.disconnected'):levelText(device.level)"))
})

test('navigation css keeps cards readable, no important rules and mobile accessibility fallbacks', () => {
  const css = readFileSync(new URL('../src/navigation.css', import.meta.url), 'utf8')
  const settings = readFileSync(new URL('../src/settings.css', import.meta.url), 'utf8')
  assert.ok(!css.includes('!important') && !settings.includes('!important'))
  assert.ok(!css.includes('.navigation-choices'))
  const choices = settings.slice(settings.indexOf('.navigation-choices {'), settings.indexOf('@media (max-width: 630px)'))
  assert.ok(choices.includes('grid-template-columns: repeat(auto-fit, minmax(min(100%, 200px), 1fr));'))
  const card = choices.slice(choices.indexOf('.navigation-choices .navigation-choice {'), choices.indexOf('.navigation-choices .navigation-choice:hover'))
  assert.ok(card.includes('display: grid;'))
  assert.ok(card.includes('grid-template-columns: minmax(0, 1fr);'))
  assert.ok(card.includes('align-content: start;'))
  assert.ok(choices.includes('.navigation-choices .navigation-choice .nav-wireframe {'))
  assert.ok(choices.includes('.navigation-choices .navigation-choice strong { display: block;'))
  assert.ok(choices.includes('.navigation-choices .navigation-choice small { display: block;'))
  assert.ok(choices.includes('.navigation-choices .navigation-choice:focus-visible'))
  const compactChoices = settings.slice(settings.indexOf('@media (max-width: 630px)'))
  assert.ok(compactChoices.includes('.navigation-choices { padding: 10px; gap: 8px; }'))
  const compact = css.slice(css.indexOf('@media (max-width: 630px)'), css.indexOf('@media (max-width: 380px)'))
  assert.ok(compact.includes('grid-template-rows: 46px minmax(0,1fr) auto;'))
  assert.ok(compact.includes('max-width: calc(100vw - 16px);'))
  assert.ok(compact.includes('width: min(304px, calc(100vw - 16px));'))
  assert.ok(compact.includes('.shell .rail-device-text') || css.includes('.shell[data-navigation="rail"]:not([data-rail-expanded="true"]) .sidebar .rail-device-text { display: none; }'))
  const fallback = css.slice(css.indexOf('.shell[data-navigation="dock"][data-reduce-transparency="true"]'))
  assert.ok(fallback.includes('.shell[data-navigation="rail"][data-reduce-transparency="true"] .sidebar'))
  assert.ok(fallback.includes('.shell[data-navigation="dock"][data-theme="contrast"] .sidebar'))
  assert.ok(fallback.includes('.shell[data-navigation="rail"][data-theme="contrast"] .sidebar'))
  const media = fallback.slice(fallback.indexOf('@media (prefers-reduced-transparency: reduce)'))
  assert.ok(media.includes('.shell[data-navigation="dock"] .sidebar,'))
  assert.ok(media.includes('.shell[data-navigation="rail"] .sidebar'))
  assert.ok(media.includes('backdrop-filter: none'))
})