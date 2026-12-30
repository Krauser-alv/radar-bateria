import test, {before, after} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {fileURLToPath} from 'node:url'
import {createServer} from 'vite'
import vue from '@vitejs/plugin-vue'
import {createSSRApp} from 'vue'
import {renderToString} from '@vue/server-renderer'
import {defaults} from '../src/model.js'
import {formatRuntimeRange} from '../src/formatDuration.js'

const root = fileURLToPath(new URL('..', import.meta.url))
const appearanceCss = readFileSync(new URL('../src/appearance.css', import.meta.url), 'utf8')
const navigationCss = readFileSync(new URL('../src/navigation.css', import.meta.url), 'utf8')
let server, i18n, SettingsView, AppearanceChoices, Indicator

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
  SettingsView = (await server.ssrLoadModule('/src/SettingsView.vue')).default
  AppearanceChoices = (await server.ssrLoadModule('/src/AppearanceChoices.vue')).default
  Indicator = (await server.ssrLoadModule('/src/Indicator.vue')).default
})

after(async () => {
  await server.close()
})

function render(component, props) {
  return renderToString(createSSRApp(component, props))
}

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
    settings: base,
    profile: base.profiles[0],
    snapshot: snapshot(),
    selectableDevices: [],
    ready: true,
    native: true,
    searching: false,
    diagnostic: false,
    prefs: () => ({}),
    action: () => {},
    flush: () => {},
    reload: () => {},
    visible: false,
    category: 'support',
    placementKey: 'group',
    shortcutDraft: base.shortcut,
    ...overrides,
  }
}

test('HUD glass preview keeps readable theme tokens instead of fixed light-on-white colors', async () => {
  const block = appearanceCss.slice(appearanceCss.indexOf('.hud-preview-glass .reading {'), appearanceCss.indexOf('.readings.style-1'))
  assert.ok(block.includes('color: var(--text)'))
  assert.ok(block.includes('--pill-state: var(--healthy)'))
  assert.ok(block.includes('.hud-preview-glass .reading[data-tone="low"] { --pill-state: var(--warning); }'))
  assert.ok(block.includes('.hud-preview-glass .reading[data-tone="critical"] { --pill-state: var(--critical); }'))
  assert.ok(block.includes('.hud-preview-glass .reading-detail small { color: var(--muted); }'))
  assert.ok(block.includes('.hud-preview-glass .reading .mic-state.muted { color: var(--critical); }'))
  assert.ok(!block.includes('#fff'))
  assert.ok(!block.includes('#b4c0cc'))
  const html = await render(Indicator, {
    rows: [{id: 'synthetic', name: 'Periférico sintético', category: 'headset', level: {percent: 80}, charging: false, runtime: {low_minutes: 120, high_minutes: 180}}],
    profile: defaults().profiles[0],
    opacity: 100,
  })
  assert.ok(html.includes('class="reading"'))
  assert.ok(html.includes('data-tone="charge"') || html.includes('data-tone="good"'))
})

test('collapsed rail relies on the accessible tooltip and never reveals a clipped label on focus', () => {
  assert.ok(navigationCss.includes('.shell[data-navigation="rail"]:not([data-rail-expanded="true"]) .sidebar .rail-device-text { display: none; }'))
  assert.ok(!navigationCss.includes('.rail-device:focus-visible .rail-device-text'))
  assert.ok(navigationCss.includes('.shell .rail-tooltip'))
  assert.ok(navigationCss.includes('.shell .sidebar .rail-device:focus-visible'))
})

test('numeric and range settings expose value units to assistive technology', async () => {
  i18n.setLanguage('es', 'es')
  const base = defaults()
  base.appearance.surface = 'glass'
  const appearance = await render(SettingsView, settingsProps({category: 'appearance', settings: base, profile: base.profiles[0]}))
  assert.ok(appearance.includes('aria-label="Intensidad de la transparencia"'))
  assert.ok(appearance.includes('aria-valuetext="50 %"'))

  const indicator = await render(SettingsView, settingsProps({category: 'indicator'}))
  assert.ok(indicator.includes('aria-label="Opacidad"'))
  assert.ok(indicator.includes('aria-valuetext="50 %"'))

  const notifications = await render(SettingsView, settingsProps({category: 'notifications'}))
  assert.ok(notifications.includes('aria-label="Umbral de aviso"'))
  assert.ok(notifications.includes('aria-valuetext="20 %"'))
  assert.ok(notifications.includes('aria-label="Días hasta el aviso"'))
  assert.ok(notifications.includes('aria-valuetext="7 días"'))

  const monitoring = await render(SettingsView, settingsProps({category: 'monitoring'}))
  assert.ok(monitoring.includes('aria-label="Intervalo de actualización de dispositivos"'))
  assert.ok(monitoring.includes('aria-label="Intervalo de XInput"'))
  assert.ok(monitoring.includes('aria-valuetext="30 s"'))

  const compact = await render(AppearanceChoices, {
    modelValue: {...defaults().appearance, surface: 'glass', glass_intensity: 65},
    profile: defaults().profiles[0],
    compact: true,
  })
  assert.ok(compact.includes('aria-label="Intensidad de la transparencia"'))
  assert.ok(compact.includes('aria-valuetext="65 %"'))
})

test('runtime range formatting is shared by cards and the floating indicator', () => {
  assert.equal(formatRuntimeRange(60, 120), '≈ 1 h – 2 h')
  assert.equal(formatRuntimeRange(60, 60), '≈ 1 h')
  assert.equal(formatRuntimeRange(1441, 1501), '≈ 1 d – 1 d 1 h')
  assert.equal(formatRuntimeRange(1441, 1501, false, '–'), '≈ 24 h 1 min–25 h 1 min')
  assert.equal(formatRuntimeRange(null, 60), '≈ — – 1 h')
  const card = readFileSync(new URL('../src/DeviceCard.vue', import.meta.url), 'utf8')
  const indicator = readFileSync(new URL('../src/Indicator.vue', import.meta.url), 'utf8')
  assert.ok(card.includes('formatRuntimeRange'))
  assert.ok(indicator.includes('formatRuntimeRange'))
  assert.ok(!card.includes("'≈ '"))
  assert.ok(!indicator.includes("'≈ '"))
})
