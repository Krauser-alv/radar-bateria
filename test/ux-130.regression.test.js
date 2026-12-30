import test, {before, after} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {fileURLToPath} from 'node:url'
import {createServer} from 'vite'
import vue from '@vitejs/plugin-vue'
import {createSSRApp} from 'vue'
import {renderToString} from '@vue/server-renderer'
import {defaults} from '../src/model.js'
import {searchSettings} from '../src/settingsSearch.js'
import {setLanguage} from '../src/i18n.js'

const root = fileURLToPath(new URL('..', import.meta.url))
let server, i18n, DevicesView, MicStatus, SettingsView, AppearanceChoices, Indicator

before(async () => {
  server = await createServer({
    root, configFile: false, appType: 'custom', logLevel: 'silent',
    plugins: [vue()], server: {middlewareMode: true},
  })
  i18n = await server.ssrLoadModule('/src/i18n.js')
  DevicesView = (await server.ssrLoadModule('/src/DevicesView.vue')).default
  MicStatus = (await server.ssrLoadModule('/src/MicStatus.vue')).default
  SettingsView = (await server.ssrLoadModule('/src/SettingsView.vue')).default
  AppearanceChoices = (await server.ssrLoadModule('/src/AppearanceChoices.vue')).default
  Indicator = (await server.ssrLoadModule('/src/Indicator.vue')).default
})

after(async () => {
  await server.close()
})

const render = (component, props) => renderToString(createSSRApp(component, props))

function snapshot(overrides = {}) {
  return {
    devices: [], known_devices: [], discovery: [], overlay_devices: [], overlay_readable: [],
    rows: [], screens: [], mics: {}, notices: [], searching: false, demo: 0, editing: false,
    reduce_transparency: false, internal_devices_shown: false, compact_open: false, fullscreen: false,
    updates: {},
    diagnostic: {platform: 'win32', version: '1.3.0', data_path: 'C:/synthetic/radar', sqlite: true},
    hud_capabilities: {floating: true, transparency: true, click_through: true, positioning: true, multi_monitor: true, global_shortcut: true, fullscreen_detection: true, drag: true, compact: false},
    ...overrides,
  }
}

function settingsProps(overrides = {}) {
  const base = defaults()
  return {
    settings: base, profile: base.profiles[0], snapshot: snapshot(), selectableDevices: [],
    ready: true, native: true, searching: false, diagnostic: false,
    prefs: () => ({}), action: () => {}, flush: () => {}, reload: () => {}, visible: false,
    category: 'appearance', placementKey: 'group', shortcutDraft: base.shortcut,
    target: {id: '', request: 0},
    ...overrides,
  }
}

function device(overrides = {}) {
  return {
    id: 'g733:test', name: 'G733 Gaming Headset', category: 'headset', source: 'logitech_g733',
    connection: 'usb_receiver', level: {percent: 80}, charging: false, at: 1000,
    ...overrides,
  }
}

function devicesProps(shownDevices, overrides = {}) {
  return {
    mics: {}, shownDevices,
    settings: {compact_cards: false, manual_order: false, poll_devices_secs: 30, poll_secs: 30, manual_devices: {}, device_order: []},
    overlayReadable: [], readingAges: {}, cardHistory: null, loadingCardHistory: false,
    searching: false, ready: true, prefs: () => ({alias: '', icon: ''}), deviceOption: () => {},
    pending: 0, linux: false, canShowHud: false, hudAvailable: false, hudOpen: false,
    ...overrides,
  }
}

test('MicStatus distinguishes muted, active and unknown states in both languages', async () => {
  for (const language of ['es', 'en']) {
    i18n.setLanguage(language, language)
    const muted = await render(MicStatus, {muted: true, showUnknown: true})
    assert.ok(muted.includes('mic-state muted'))
    assert.ok(!muted.includes('unknown'))
    const active = await render(MicStatus, {muted: false, showUnknown: true})
    assert.ok(active.includes('class="mic-state"'))
    assert.ok(!active.includes('mic-state muted'))
    assert.ok(!active.includes('mic-state unknown'))
    const unknown = await render(MicStatus, {muted: null, showUnknown: true})
    assert.ok(unknown.includes('mic-state unknown'))
    assert.ok(unknown.includes('aria-label="' + i18n.t('redesign.mic_unknown') + '"'))
    const hidden = await render(MicStatus, {muted: null, showUnknown: false})
    assert.ok(!hidden.includes('mic-state'))
  }
  i18n.setLanguage('es', 'es')
})

test('mic state renders in detailed and compact cards and stays hidden for incompatible devices', async () => {
  i18n.setLanguage('es', 'es')
  for (const compact of [false, true]) {
    const settings = {...devicesProps([]).settings, compact_cards: compact}
    for (const [muted, marker] of [[true, 'mic-state muted'], [false, 'mic-state"'], [null, 'mic-state unknown']]) {
      const mics = muted === null ? {} : {'g733:test': muted}
      const html = await render(DevicesView, devicesProps([device()], {mics, settings}))
      if (compact) assert.ok(html.includes('dense-grid'))
      assert.ok(html.includes(marker), `${marker} (compact=${compact})`)
    }
    const incompatible = await render(DevicesView, devicesProps([
      device({id: 'ble:mouse', name: 'Mouse', category: 'mouse', source: 'ble', connection: 'bluetooth_le'}),
    ], {mics: {}, settings}))
    assert.ok(!incompatible.includes('mic-state'))
  }
  const withMic = await render(DevicesView, devicesProps([device()], {
    mics: {'g733:test': true},
    cardHistory: {last_readings: {}},
  }))
  assert.ok(withMic.includes('aria-label="' + i18n.t('mic.muted') + '"'))
})

test('floating preview uses the same microphone state as the native indicator', async () => {
  i18n.setLanguage('es', 'es')
  const profile = defaults().profiles[0]
  for (const muted of [true, false]) {
    const html = await render(Indicator, {
      rows: [{id: 'g733:test', name: 'G733', category: 'headset', level: {percent: 80}, charging: false, mic_muted: muted}],
      profile, opacity: 100,
    })
    assert.ok(html.includes('with-mic'))
    assert.ok(html.includes(muted ? 'mic-state muted' : 'class="mic-state'))
  }
  const html = await render(Indicator, {
    rows: [{id: 'ble:mouse', name: 'Mouse', category: 'mouse', level: {percent: 80}, charging: false}],
    profile, opacity: 100,
  })
  assert.ok(!html.includes('mic-state'))
})

test('global settings catalog finds individual controls in Spanish and English without accents', () => {
  setLanguage('es', 'es')
  const accentless = searchSettings('microfono', {native: true, linux: false})
  assert.ok(accentless.some(item => item.settingId === 'setting-hud' && item.category === 'indicator'))
  assert.ok(searchSettings('almacenamiento', {native: true}).some(item => item.category === 'data'))
  assert.equal(searchSettings('almacenamiento', {native: false}).length, 0)
  assert.equal(searchSettings('memoria', {native: true, linux: true}).length, 0)
  assert.ok(searchSettings('memoria', {native: true, linux: false}).some(item => item.settingId === 'setting-rendering'))
  assert.ok(searchSettings('intervalos', {native: true}).some(item => item.settingId === 'setting-interval'))
  assert.ok(searchSettings('actualizaciones', {native: true}).some(item => item.settingId === 'setting-updates'))
  assert.ok(searchSettings('navegacion', {native: true}).some(item => item.settingId === 'setting-navigation'))
  assert.ok(searchSettings('apariencia', {native: true}).some(item => item.settingId === 'setting-theme'))

  setLanguage('en', 'en')
  assert.ok(searchSettings('storage', {native: true}).some(item => item.category === 'data'))
  assert.ok(searchSettings('opacity', {native: true}).some(item => item.settingId === 'setting-opacity'))
  assert.ok(searchSettings('updates', {native: true}).some(item => item.settingId === 'setting-updates'))
  assert.ok(searchSettings('memory', {native: true, linux: false}).some(item => item.settingId === 'setting-rendering'))
  assert.ok(searchSettings('keyboard', {native: true}).length === 0)
  setLanguage('es', 'es')
})

test('settings keep a single search entry point and every catalog target exists in the view', async () => {
  const source = readFileSync(new URL('../src/SettingsView.vue', import.meta.url), 'utf8')
  assert.ok(!source.includes('settings-search'))
  assert.ok(!source.includes('settings-results'))
  assert.ok(!source.includes('appearance.material'))
  assert.ok(!source.includes('appearance.intensity'))
  const quick = readFileSync(new URL('../src/QuickCommands.vue', import.meta.url), 'utf8')
  assert.ok(quick.includes("from './settingsSearch.js'"))
  assert.ok(!source.includes('searchable'))
  i18n.setLanguage('es', 'es')
  const expected = {
    appearance: ['setting-theme', 'setting-language', 'setting-cards', 'setting-order', 'setting-reduce-motion', 'setting-navigation', 'setting-rendering', 'setting-palette', 'setting-icon'],
    indicator: ['setting-hud', 'setting-style', 'setting-orientation', 'setting-size', 'setting-controllers', 'setting-opacity', 'setting-hud-glass', 'setting-smart', 'setting-game', 'setting-shortcut'],
    notifications: ['setting-notifications', 'setting-low-alerts', 'setting-threshold', 'setting-test-battery', 'setting-charge-alert', 'setting-full-alert', 'setting-stale-alert', 'setting-stale-days'],
    monitoring: ['setting-startup-toggle', 'setting-startup-minimized', 'setting-tray-close', 'setting-interval', 'setting-bluetooth', 'setting-internal', 'setting-xinput-interval', 'setting-xinput-threshold'],
    support: ['setting-updates', 'setting-help'],
    data: ['setting-history'],
  }
  for (const [category, targets] of Object.entries(expected)) {
    const html = await render(SettingsView, settingsProps({category}))
    assert.ok(html.includes('settings-tabs'))
    for (const target of targets) assert.ok(html.includes('id="' + target + '"'), category + ':' + target)
  }
  for (const item of searchSettings('ajuste', {native: true})) {
    const html = await render(SettingsView, settingsProps({category: item.category}))
    assert.ok(html.includes('id="' + item.settingId + '"'), item.key)
  }
})

test('legacy glass preferences load without the panel glass controls', async () => {
  i18n.setLanguage('es', 'es')
  const base = defaults()
  base.appearance.surface = 'glass'
  base.appearance.glass_intensity = 80
  const html = await render(SettingsView, settingsProps({category: 'appearance', settings: base, profile: base.profiles[0]}))
  assert.ok(!html.includes('setting-material'))
  assert.ok(!html.includes('Cristal'))
  assert.ok(!html.includes('Intensidad de la transparencia'))
  assert.ok(html.includes('id="setting-theme"'))
  const compact = await render(AppearanceChoices, {
    modelValue: {...defaults().appearance, surface: 'glass', glass_intensity: 80},
    profile: base.profiles[0], compact: true,
  })
  assert.ok(!compact.includes('surface-modes'))
  assert.ok(!compact.includes('glass_intensity'))
  const app = readFileSync(new URL('../src/App.vue', import.meta.url), 'utf8')
  assert.ok(!app.includes('data-surface'))
  assert.ok(!app.includes('glass-strength'))
})
