import test, {before, after} from 'node:test'
import assert from 'node:assert/strict'
import {fileURLToPath} from 'node:url'
import {createServer} from 'vite'
import vue from '@vitejs/plugin-vue'
import {createSSRApp} from 'vue'
import {renderToString} from '@vue/server-renderer'
import {buildChart, buildDischargeChart} from '../src/healthPresentation.js'

const root = fileURLToPath(new URL('..', import.meta.url))
let server, BatteryHealthCard, Indicator, DeviceCard

before(async () => {
  server = await createServer({
    root,
    configFile: false,
    appType: 'custom',
    logLevel: 'silent',
    plugins: [vue()],
    server: {middlewareMode: true},
  })
  BatteryHealthCard = (await server.ssrLoadModule('/src/BatteryHealthCard.vue')).default
  Indicator = (await server.ssrLoadModule('/src/Indicator.vue')).default
  DeviceCard = (await server.ssrLoadModule('/src/DeviceCard.vue')).default
})

after(async () => {
  await server.close()
})

function render(component, props) {
  return renderToString(createSSRApp(component, props))
}

function peripheral(overrides = {}) {
  return {
    id: 'demo:peripheral',
    name: 'Auriculares sintéticos',
    source: 'ble',
    charge: {percent: 72},
    charging: false,
    stale: false,
    manual: false,
    metadata: {},
    ...overrides,
  }
}

function trends(overrides = {}) {
  return {
    chart: [25, 40, 30],
    recent_charge: [[1000, 72], [1060, 65], [1120, 58]],
    tier: false,
    valid_sessions: 3,
    rate_min_sessions: 5,
    observed_seconds: 3600,
    confidence: 'medium',
    baseline_minutes: 90,
    recent_minutes: 80,
    rate_per_hour: 10,
    last_full: 1700000000,
    first_seen: 1699000000,
    direction: 'stable',
    estimated_total_minutes: null,
    ordinal_minutes: null,
    observed_segment_minutes: null,
    rate_band: null,
    ordinal_band: null,
    ...overrides,
  }
}

test('expanded peripheral card renders history and discharge charts from synthetic data', async () => {
  const entry = peripheral({trends: trends()})
  const html = await render(BatteryHealthCard, {
    entry,
    name: entry.name,
    options: {},
    initiallyOpen: true,
    today: new Date(2024, 1, 29),
  })
  assert.ok(html.includes('class="health-details"'))
  assert.ok(html.includes('class="health-chart discharge-chart"'))
  assert.ok(html.includes('class="health-chart"'))
  assert.ok(html.includes('<polyline points="' + buildChart(entry.trends.chart) + '"'))
  assert.ok(html.includes('<path d="' + buildDischargeChart(entry.trends.recent_charge, false).path + '"'))
  assert.ok(!html.includes('undefined'))
  assert.ok(!html.includes('NaN'))
  assert.ok(html.includes('Auriculares sintéticos'))
})

test('expanded peripheral card without history shows an empty chart and no SVG paths', async () => {
  const entry = peripheral({
    name: 'Sin historial sintético',
    trends: trends({
      chart: null,
      recent_charge: null,
      valid_sessions: 0,
      observed_seconds: 0,
      baseline_minutes: null,
      recent_minutes: null,
      rate_per_hour: null,
      last_full: null,
      first_seen: null,
      confidence: 'none',
    }),
  })
  const html = await render(BatteryHealthCard, {
    entry,
    name: entry.name,
    options: {},
    initiallyOpen: true,
    today: new Date(2024, 1, 29),
  })
  assert.ok(html.includes('class="health-details"'))
  assert.ok(html.includes('class="health-empty-chart"'))
  assert.ok(html.includes('Todavía no hay sesiones suficientes para una gráfica.'))
  assert.ok(!html.includes('<polyline'))
  assert.ok(!html.includes('viewBox="0 0 200 40"'))
  assert.ok(!html.includes('viewBox="0 0 200 34"'))
  assert.ok(!html.includes('undefined'))
})

test('expanded internal card renders battery details with local leap-day date', async () => {
  const html = await render(BatteryHealthCard, {
    entry: {
      id: 'demo:battery',
      source: 'upower',
      health: 87,
      condition: 'good',
      charge: {percent: 80},
      state: 'discharging',
      design_mwh: 50000,
      full_mwh: 43500,
      wear: 13,
      cycles: 120,
      runtime_minutes: 1501,
      recommendation: 'stable',
      stale: false,
      metadata: {power: 'integrated', installed: '2023-02-28'},
    },
    name: 'Batería principal',
    internal: true,
    options: {power: 'integrated', installed: '2023-02-28'},
    initiallyOpen: true,
    today: new Date(2024, 1, 29),
  })
  assert.ok(html.includes('class="health-details"'))
  assert.ok(html.includes('87 %'))
  assert.ok(html.includes('25 h 1 min'))
  assert.ok(html.includes('data-condition="good"'))
  assert.ok(html.includes('max="2024-02-29"'))
  assert.ok(html.includes('1 año'))
  assert.ok(!html.includes('<polyline'))
  assert.ok(!html.includes('undefined'))
})

test('local shared date handles midnight of a new month without extra clocks', async () => {
  const html = await render(BatteryHealthCard, {
    entry: {
      id: 'demo:battery',
      source: 'upower',
      health: 91,
      condition: 'good',
      charge: {percent: 100},
      state: 'full',
      stale: false,
      metadata: {installed: '2024-04-30'},
    },
    name: 'Batería principal',
    internal: true,
    options: {installed: '2024-04-30'},
    initiallyOpen: true,
    today: new Date(2024, 4, 1, 0, 0, 0),
  })
  assert.ok(html.includes('max="2024-05-01"'))
  assert.ok(html.includes('Menos de un mes'))
})

test('indicator shows XInput tiers as levels and keeps full hour-minute runtimes', async () => {
  const html = await render(Indicator, {
    rows: [
      {id: 'demo:xinput', name: 'Mando XInput', level: {tier: 1}, charging: false},
      {id: 'demo:percent', name: 'Mouse sintético', level: {percent: 80}, charging: false,
        runtime: {low_minutes: 1441, high_minutes: 1501}},
    ],
    profile: {style: 1, size: 100, horizontal: false, theme: {mode: 'dark'}},
    layout: null,
    extra: 0,
    opacity: 100,
  })
  assert.ok(html.includes('Mando XInput'))
  assert.ok(html.includes('Baja'))
  assert.ok(!html.includes('≈5%'))
  assert.ok(!html.includes('≈35%'))
  assert.ok(!html.includes('≈65%'))
  assert.ok(html.includes('80%'))
  assert.ok(html.includes('≈ 24 h 1 min–25 h 1 min'))
})

test('card renders in English with long names and missing readings', async () => {
  const i18n = await server.ssrLoadModule('/src/i18n.js')
  try {
    i18n.setLanguage('en', 'en')
    const entry = peripheral({
      name: 'Periférico sintético con un nombre muy largo para comprobar el ajuste de línea',
      charge: 'unknown',
      trends: trends({chart: null, recent_charge: null, valid_sessions: 0, observed_seconds: 0,
        baseline_minutes: null, recent_minutes: null, rate_per_hour: null, last_full: null,
        first_seen: null, confidence: 'none'}),
    })
    const html = await render(BatteryHealthCard, {
      entry, name: entry.name, options: {}, initiallyOpen: true, today: new Date(2024, 1, 29),
    })
    assert.ok(html.includes(entry.name))
    assert.ok(html.includes('No reading'))
    assert.ok(html.includes('There are too few sessions to draw a chart.'))
    assert.ok(!html.includes('undefined'))
  } finally {
    i18n.setLanguage('es', 'es')
  }
})

test('device card keeps compact day runtime formatting', async () => {
  const html = await render(DeviceCard, {
    device: {
      id: 'demo:device', name: 'Periférico sintético', category: 'headset',
      source: 'ble', connection: 'bluetooth', level: {percent: 80},
    },
    options: {icon: 'bolt', alias: ''},
    readingAge: '', lastSeen: '',
    chart: {runtime: {low_minutes: 1441, high_minutes: 1501, recent: true, target: 'Crítica'}},
    historyEnabled: true, manualOrder: false, notifyStale: false,
    canConfigure: true, canMoveUp: false, canMoveDown: false, manualReading: null,
  })
  assert.ok(html.includes('≈ 1 d – 1 d 1 h'))
})
