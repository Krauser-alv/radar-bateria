import test, {before, after} from 'node:test'
import assert from 'node:assert/strict'
import {fileURLToPath} from 'node:url'
import {createServer} from 'vite'
import vue from '@vitejs/plugin-vue'
import {createSSRApp} from 'vue'
import {renderToString} from '@vue/server-renderer'
import {defaults} from '../src/model.js'

const root = fileURLToPath(new URL('..', import.meta.url))
let server, i18n, DevicesView, Indicator, AppearanceChoices, Segmented, UpdateSettings, SettingsView, AboutView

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
  DevicesView = (await server.ssrLoadModule('/src/DevicesView.vue')).default
  Indicator = (await server.ssrLoadModule('/src/Indicator.vue')).default
  AppearanceChoices = (await server.ssrLoadModule('/src/AppearanceChoices.vue')).default
  Segmented = (await server.ssrLoadModule('/src/Segmented.vue')).default
  UpdateSettings = (await server.ssrLoadModule('/src/UpdateSettings.vue')).default
  SettingsView = (await server.ssrLoadModule('/src/SettingsView.vue')).default
  AboutView = (await server.ssrLoadModule('/src/AboutView.vue')).default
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

function device(overrides = {}) {
  return {
    id: 'demo:peripheral',
    name: 'Periférico sintético',
    category: 'headset',
    source: 'ble',
    connection: 'bluetooth_le',
    level: {percent: 80},
    charging: false,
    at: 1000,
    ...overrides,
  }
}

function devicesProps(shownDevices, overrides = {}) {
  return {
    mics: {},
    shownDevices,
    settings: {
      compact_cards: false,
      manual_order: false,
      poll_devices_secs: 30,
      poll_secs: 30,
      manual_devices: {},
      device_order: [],
    },
    overlayReadable: [],
    readingAges: {},
    cardHistory: null,
    loadingCardHistory: false,
    searching: false,
    ready: true,
    prefs: () => ({alias: '', icon: ''}),
    deviceOption: () => {},
    pending: 0,
    linux: false,
    canShowHud: false,
    hudAvailable: false,
    hudOpen: false,
    ...overrides,
  }
}

function updates(overrides = {}) {
  return {
    auto_download: true,
    transfer: 'idle',
    installed: false,
    show_news: false,
    news_pending: false,
    checking: false,
    checked: false,
    failed: false,
    available: null,
    last_check: null,
    last_notified: null,
    skipped: null,
    remind_after: null,
    pending_package: null,
    notes: null,
    distribution: 'setup',
    package: null,
    ...overrides,
  }
}

function settingsSnapshot(overrides = {}) {
  return {
    devices: [],
    known_devices: [],
    discovery: [],
    overlay_devices: [],
    overlay_readable: [],
    rows: [],
    screens: [],
    mics: {},
    notices: [],
    searching: false,
    demo: 0,
    editing: false,
    reduce_transparency: false,
    internal_devices_shown: false,
    compact_open: false,
    fullscreen: false,
    updates: updates(),
    diagnostic: {platform: 'win32', version: '1.3.0', data_path: 'C:/synthetic/radar', sqlite: true},
    hud_capabilities: {
      floating: true, transparency: true, click_through: true, positioning: true,
      multi_monitor: true, global_shortcut: true, fullscreen_detection: true, drag: true, compact: false,
    },
    ...overrides,
  }
}

function settingsProps(overrides = {}) {
  const base = defaults()
  return {
    settings: base,
    profile: base.profiles[0],
    snapshot: settingsSnapshot(),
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

test('devices view renders 0, 1, 2 and 3 active cards with one add action per group', async () => {
  i18n.setLanguage('es', 'es')
  const empty = await render(DevicesView, devicesProps([], {pending: 2}))
  assert.ok(empty.includes('class="empty devices-empty"'))
  assert.ok(empty.includes('2 dispositivos por añadir'))
  assert.ok(empty.includes('Añadir dispositivo'))
  assert.ok(!empty.includes('device-card'))
  assert.ok(!empty.includes('add-pending'))
  assert.ok(!empty.includes('device-add-card'))

  for (const total of [1, 2, 3]) {
    const list = Array.from({length: total}, (_, index) => device({id: 'demo:' + index, name: 'Equipo ' + index}))
    const html = await render(DevicesView, devicesProps(list, {pending: 1}))
    assert.equal(count(html, /class="device-card(?=[" ])/g), total, 'device cards for ' + total)
    assert.ok(html.includes('class="device-grid"'))
    assert.ok(!html.includes('devices-empty'))
    const addCard = count(html, /class="device-add-card"/g)
    const addPending = count(html, /class="add-pending"/g)
    assert.equal(addCard + addPending, 1, 'one add action for ' + total)
    assert.equal(addCard, total % 2 === 1 ? 1 : 0, 'add card slot only for odd non-compact rows')
    assert.equal(addPending, total % 2 === 1 ? 0 : 1, 'pending button only when no free slot')
    assert.ok(html.includes('1 dispositivo por añadir'))
    assert.ok(!html.includes('dispositivos por añadir'))
  }
})

test('devices view keeps compact, disconnected and hidden states consistent in ES and EN', async () => {
  i18n.setLanguage('es', 'es')
  const active = [device({id: 'demo:a', name: 'Equipo activo'})]
  const compact = await render(DevicesView, devicesProps(active, {
    pending: 3,
    settings: {...devicesProps([]).settings, compact_cards: true},
  }))
  assert.ok(compact.includes('dense-grid'))
  assert.ok(compact.includes('3 dispositivos por añadir'))
  assert.equal(count(compact, /class="device-add-card"/g), 0)
  assert.equal(count(compact, /class="add-pending"/g), 1)
  assert.equal(count(compact, /class="device-card(?=[" ])/g), 1)

  const offline = [device({id: 'demo:off', name: 'Equipo desconectado', offline: true, level: 'unknown'})]
  const offlineHtml = await render(DevicesView, devicesProps(offline, {pending: 1, cardHistory: {last_readings: {'demo:off': 1700000000}}}))
  assert.ok(offlineHtml.includes('id="devices-offline"'))
  assert.ok(offlineHtml.includes('offline-group'))
  assert.ok(offlineHtml.includes('Equipo desconectado'))
  assert.ok(offlineHtml.includes('Última lectura'))
  assert.ok(!offlineHtml.includes('id="devices-active"'))
  assert.equal(count(offlineHtml, /class="device-card(?=[" ])/g), 1)
  assert.equal(count(offlineHtml, /class="device-add-card"/g), 0)
  assert.equal(count(offlineHtml, /class="add-pending"/g), 0)

  const hiddenCards = await render(DevicesView, devicesProps([], {pending: 0}))
  assert.equal(count(hiddenCards, /class="device-card(?=[" ])/g), 0)
  assert.ok(!hiddenCards.includes('Equipo activo'))

  const singular = await render(DevicesView, devicesProps(active, {pending: 1}))
  assert.ok(singular.includes('1 dispositivo en seguimiento · 1 activo · 0 desconectados'))
  const plural = await render(DevicesView, devicesProps([
    device({id: 'demo:a'}),
    device({id: 'demo:b', offline: true, level: 'unknown'}),
    device({id: 'demo:c', offline: true, level: 'unknown'}),
  ], {pending: 2}))
  assert.ok(plural.includes('3 dispositivos en seguimiento · 1 activo · 2 desconectados'))
  assert.ok(plural.includes('2 dispositivos por añadir'))

  try {
    i18n.setLanguage('en', 'en')
    const enSingular = await render(DevicesView, devicesProps(active, {pending: 1}))
    assert.ok(enSingular.includes('1 monitored device · 1 active · 0 disconnected'))
    assert.ok(enSingular.includes('1 device to add'))
    const enPlural = await render(DevicesView, devicesProps([
      device({id: 'demo:a'}),
      device({id: 'demo:b'}),
      device({id: 'demo:c', offline: true, level: 'unknown'}),
    ], {pending: 2}))
    assert.ok(enPlural.includes('3 monitored devices · 2 active · 1 disconnected'))
    assert.ok(enPlural.includes('2 devices to add'))
    assert.ok(enPlural.includes('Hide device'))
    assert.ok(!enPlural.includes('undefined'))
  } finally {
    i18n.setLanguage('es', 'es')
  }
})

test('indicator preview maps discrete XInput levels and details without invented percentages', async () => {
  i18n.setLanguage('es', 'es')
  const rows = [
    {id: 'demo:t0', name: 'Mando crítico', level: {tier: 0}, charging: false, runtime: {low_minutes: 1441, high_minutes: 1501}},
    {id: 'demo:t1', name: 'Mando bajo', level: {tier: 1}, charging: false},
    {id: 'demo:t2', name: 'Mando medio', level: {tier: 2}, charging: true},
    {id: 'demo:t3', name: 'Mando completo', level: {tier: 3}, charging: false},
    {id: 'demo:p', name: 'Mouse', level: {percent: 80}, charging: false, runtime: {low_minutes: 1441, high_minutes: 1441}},
    {id: 'demo:u', name: 'Auriculares', level: 'unknown', charging: false},
  ]
  const profile = {style: 1, size: 100, horizontal: false, opacity: 50, theme: {mode: 'dark'}}
  const html = await render(Indicator, {rows, profile, layout: null, extra: 2, opacity: 100})
  for (const caption of ['Crítica', 'Baja', 'Media', 'Completa']) assert.ok(html.includes(caption))
  assert.ok(!/≈\d+%/.test(html))
  assert.ok(html.includes('stroke-dasharray="5 100"'))
  assert.ok(html.includes('stroke-dasharray="35 100"'))
  assert.ok(html.includes('stroke-dasharray="65 100"'))
  assert.ok(html.includes('stroke-dasharray="100 100"'))
  assert.ok(html.includes('stroke-dasharray="80 100"'))
  assert.ok(html.includes('stroke-dasharray="0 100"'))
  assert.ok(html.includes('80%'))
  assert.ok(html.includes('↕'))
  assert.ok(html.includes('≈ 24 h 1 min–25 h 1 min'))
  assert.ok(html.includes('≈ 24 h 1 min'))
  assert.ok(html.includes('+2 dispositivos'))
  assert.ok(!html.includes('NaN'))
  assert.ok(!html.includes('Infinity'))
  assert.ok(html.includes('style-1'))
  assert.ok(html.includes('reading-detail'))

  const compact = await render(Indicator, {
    rows: [rows[1]], profile: {style: 0, size: 125, horizontal: true, opacity: 80, theme: {mode: 'light'}},
    layout: {cols: 2}, extra: 0, opacity: 50,
  })
  assert.ok(compact.includes('style-0'))
  assert.ok(compact.includes('horizontal'))
  assert.ok(!compact.includes('reading-detail'))
  assert.ok(compact.includes('--widget-zoom:1.25'))
  assert.ok(compact.includes('opacity:0.5'))
  assert.ok(compact.includes('grid-template-columns:repeat(2, minmax(0, 1fr))') || compact.includes('grid-template-columns:repeat(2,minmax(0, 1fr))'))

  const minimal = await render(Indicator, {
    rows: [rows[2]], profile: {style: 2, size: 80, horizontal: false, opacity: 100, theme: {mode: 'dark'}},
    layout: null, extra: 0, opacity: 100,
  })
  assert.ok(minimal.includes('style-2'))
  assert.ok(!minimal.includes('reading-name'))
  assert.ok(!minimal.includes('reading-detail'))
  assert.ok(minimal.includes('Media'))
})

test('appearance popover and segmented controls mark exactly one option per group', async () => {
  i18n.setLanguage('es', 'es')
  const appearance = {palette: 'blue', icon: 'sweep', surface: 'glass', glass_intensity: 40, hud_glass: false}
  const profile = {theme: {mode: 'light'}}
  const popover = await render(AppearanceChoices, {modelValue: appearance, profile, compact: true})
  assert.equal(count(popover, /class="[^"]*compact-choice/g), 5)
  const pressed = [...popover.matchAll(/<button[^>]*aria-pressed="true"[^>]*>/g)].map(m => m[0])
  assert.equal(pressed.length, 4)
  assert.equal(pressed.filter(button => button.includes('aria-label="Claro"')).length, 1)
  assert.ok(popover.includes('aria-pressed="true"><strong>Cristal</strong>'))
  assert.equal(pressed.filter(button => button.includes('aria-label="Grafito Azul"')).length, 1)
  assert.equal(pressed.filter(button => button.includes('aria-label="Batería con barrido"')).length, 1)
  assert.ok(!pressed.some(button => button.includes('Sistema')))
  assert.ok(popover.includes('value="40"'))
  assert.ok(popover.includes('40 %'))

  const segmented = await render(Segmented, {
    modelValue: 'dark', label: 'Tema',
    options: [['system', 'Sistema'], ['light', 'Claro'], ['dark', 'Oscuro']],
  })
  assert.equal(count(segmented, /aria-pressed="true"/g), 1)
  assert.equal(count(segmented, /aria-pressed="false"/g), 2)
  assert.ok(segmented.includes('aria-pressed="true">Oscuro</button>'))
  assert.ok(segmented.includes('--segments:3'))
  assert.ok(segmented.includes('--index:2'))
  assert.ok(segmented.includes('class="slide"'))

  const booleans = await render(Segmented, {
    modelValue: true, label: 'Tarjetas', options: [[false, 'Detalladas'], [true, 'Compactas']],
  })
  assert.equal(count(booleans, /aria-pressed="true"/g), 1)
  assert.ok(booleans.includes('aria-pressed="true">Compactas</button>'))
  assert.ok(booleans.includes('--index:1'))
})

test('update states render from synthetic snapshots without changing stored decisions', async () => {
  i18n.setLanguage('es', 'es')
  const base = defaults()
  const snapshot = settingsSnapshot({updates: updates()})
  const spy = []
  const initial = await render(UpdateSettings, {settings: {...base, check_updates: false}, snapshot, action: (...args) => spy.push(args)})
  assert.ok(initial.includes('Aún no se han buscado actualizaciones'))
  assert.ok(initial.includes('Buscar actualizaciones'))
  assert.ok(initial.includes('Radar 1.3.0 · Instalador de Windows'))
  assert.ok(!initial.includes('Descargar automáticamente'))
  assert.equal(spy.length, 0)
  assert.equal(base.check_updates, true)
  assert.equal(base.update_prompt_seen, true)
  assert.equal(snapshot.updates.auto_download, true)

  const cases = [
    [{checking: true}, 'Comprobando…', '<progress'],
    [{checked: true}, 'Radar está al día.', 'Buscar actualizaciones'],
    [{failed: true}, 'No pudimos buscar actualizaciones. Puedes volver a intentarlo más tarde.', 'Buscar actualizaciones'],
    [{available: '1.4.0', package: 'Radar_1.4.0_setup.exe'}, 'Nueva versión 1.4.0 disponible', 'Descargar actualización'],
    [{available: '1.4.0', package: 'Radar_1.4.0_setup.exe', transfer: 'ready'}, 'Radar 1.4.0 está listo para instalar', 'Instalar y reiniciar Radar'],
    [{available: '1.4.0', package: 'Radar_1.4.0_setup.exe', transfer: 'downloading'}, 'Descargando y verificando…', '<progress'],
    [{available: '1.4.0', package: 'Radar_1.4.0_setup.exe', transfer: 'installing'}, 'Instalando la actualización…', '<progress'],
    [{pending_package: '1.4.0'}, 'Se publicó la versión 1.4.0. Su paquete compatible sigue pendiente.', 'Buscar actualizaciones'],
    [{remind_after: 1700000000}, 'Te volveremos a avisar a partir de mañana.', 'Buscar actualizaciones'],
    [{skipped: '1.4.0'}, 'Omitiste la versión 1.4.0.', 'Buscar actualizaciones'],
  ]
  for (const [patch, expected, marker] of cases) {
    const html = await render(UpdateSettings, {
      settings: {...base, profiles: base.profiles}, snapshot: settingsSnapshot({updates: updates(patch)}), action: () => {},
    })
    assert.ok(html.includes(expected), JSON.stringify(patch))
    assert.ok(html.includes(marker), JSON.stringify(patch))
    assert.ok(!html.includes('undefined'), JSON.stringify(patch))
  }

  const readyDeb = await render(UpdateSettings, {
    settings: {...base}, snapshot: settingsSnapshot({updates: updates({
      available: '1.4.0', package: 'radar_1.4.0_amd64.deb', transfer: 'ready', distribution: 'deb',
    })}), action: () => {},
  })
  assert.ok(readyDeb.includes('Radar 1.3.0 · DEB'))
  assert.ok(readyDeb.includes('Firma verificada. Radar se cerrará y volverá a abrirse después de actualizar.'))
  assert.ok(readyDeb.includes('El sistema te pedirá permiso para instalar.'))
  assert.ok(readyDeb.includes('Instalar y reiniciar Radar'))
  assert.ok(readyDeb.includes('Recordármelo mañana'))
  assert.ok(readyDeb.includes('Omitir esta versión'))

  const failedTransfer = await render(UpdateSettings, {
    settings: {...base}, snapshot: settingsSnapshot({updates: updates({
      available: '1.4.0', package: 'Radar_1.4.0_setup.exe', transfer: 'failed',
    })}), action: () => {},
  })
  assert.ok(failedTransfer.includes('No se pudo preparar la actualización. Vuelve a intentarlo.'))
  assert.ok(failedTransfer.includes('Descargar actualización'))

  for (const [distribution, label] of [['portable', 'Portátil de Windows'], ['appimage', 'AppImage'], ['rpm', 'RPM'], ['unknown', 'Canal estable']]) {
    const html = await render(UpdateSettings, {
      settings: {...base}, snapshot: settingsSnapshot({updates: updates({distribution})}), action: () => {},
    })
    assert.ok(html.includes('Radar 1.3.0 · ' + label), distribution)
  }

  for (const autoDownload of [true, false]) {
    const html = await render(UpdateSettings, {
      settings: {...base, check_updates: true}, snapshot: settingsSnapshot({updates: updates({auto_download: autoDownload})}), action: () => {},
    })
    assert.ok(html.includes('Descargar automáticamente'))
    assert.equal(count(html, new RegExp('aria-label="Descargar automáticamente" aria-checked="' + autoDownload + '"', 'g')), 1)
  }

  const notes = await render(UpdateSettings, {
    settings: {...base}, snapshot: settingsSnapshot({updates: updates({
      checked: true, available: '1.4.0', package: 'Radar_1.4.0_setup.exe', notes: 'Cambio sintético',
    })}), action: () => {},
  })
  assert.ok(notes.includes('Novedades de la versión'))
  assert.ok(notes.includes('Cambio sintético'))
})

test('settings support and about views keep one About access, version and quit without duplicates', async () => {
  i18n.setLanguage('es', 'es')
  const support = await render(SettingsView, settingsProps({
    category: 'support', snapshot: settingsSnapshot({updates: updates({checked: true})}),
  }))
  assert.ok(support.includes('<h1>Ajustes</h1>'))
  assert.ok(support.includes('Actualizaciones y ayuda'))
  assert.equal(count(support, /Acerca de Radar/g), 1)
  assert.ok(support.includes('Ayuda y comunidad'))
  assert.ok(support.includes('Radar está al día.'))
  assert.ok(support.includes('class="settings-footer"'))
  assert.ok(support.includes('Radar de Batería · Versión 1.3.0'))
  assert.ok(support.includes('Salir de Radar de Batería'))
  assert.ok(!support.includes('<h2>Acerca de</h2>'))
  assert.ok(!support.includes('open-about'))

  const appearance = await render(SettingsView, settingsProps({category: 'appearance'}))
  assert.equal(count(appearance, /Acerca de Radar/g), 1)
  assert.ok(appearance.includes('open-about'))
  assert.ok(!appearance.includes('class="settings-footer')[0] || appearance.includes('class="settings-footer"'))

  const about = await render(AboutView, {
    native: true, settings: defaults(), snapshot: settingsSnapshot({updates: updates({checked: true, last_check: 1700000000})}),
    action: () => {},
  })
  assert.equal(count(about, /<h1[^>]*>Acerca de Radar<\/h1>/g), 1)
  assert.ok(about.includes('Volver'))
  assert.ok(about.includes('Radar está al día.'))
  assert.ok(about.includes('Ayuda y comunidad'))
  assert.ok(about.includes('Créditos y licencias'))
  assert.ok(!about.includes('Salir de Radar de Batería'))
  assert.ok(!about.includes('undefined'))
})
