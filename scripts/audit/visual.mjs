import { mkdir, writeFile } from 'node:fs/promises'
import { dirname, join, resolve } from 'node:path'
import { DatabaseSync } from 'node:sqlite'
import { execFileSync } from 'node:child_process'
import assert from 'node:assert/strict'

const [engine, endpoint, application, output, width='1120', height='720'] = process.argv.slice(2)
const directory = resolve(output)
const data = join(dirname(resolve(application)), 'Volt-health-review')
const now = Math.floor(Date.now() / 1000)
const settings = {
  version: 4, enabled: false, shortcut_enabled: false, bluetooth: false,
  tracked: ['manual:keyboard', 'manual:mouse', 'audit:controller'],
  manual_devices: {
    'manual:keyboard': { name: 'Teclado de prueba', category: 'keyboard', percent: 74, at: now },
    'manual:mouse': { name: 'Ratón de prueba', category: 'mouse', percent: 8, at: now },
  },
}
const pause = ms => new Promise(resolve => setTimeout(resolve, ms))

async function prepare() {
  await mkdir(directory, { recursive: true })
  await mkdir(data, { recursive: false }) // Require a new, isolated profile.
  await writeFile(join(data, 'settings.json'), JSON.stringify(settings))
  const db = new DatabaseSync(join(data, 'history.sqlite3'))
  db.exec(`
    CREATE TABLE device_catalog (id TEXT PRIMARY KEY, name TEXT NOT NULL, category TEXT NOT NULL);
    CREATE TABLE readings(id INTEGER PRIMARY KEY, device TEXT NOT NULL, name TEXT NOT NULL, source TEXT NOT NULL,
      session INTEGER NOT NULL, at INTEGER NOT NULL, until INTEGER NOT NULL, kind TEXT NOT NULL, level INTEGER NOT NULL, charging INTEGER NOT NULL);
    INSERT INTO device_catalog VALUES ('audit:controller','Mando de prueba','controller');
  `)
  const insert = db.prepare("INSERT INTO readings VALUES(NULL,'audit:controller','Mando de prueba','upower',1,?,?,'percent',?,0)")
  for (const [index, level] of [81, 75, 68, 59, 52].entries()) {
    const at = now - 86400 + 1800 * index
    insert.run(at, at + 1600, level)
  }
  db.close()
}
if (engine === 'prepare') {
  await prepare()
  process.exit(0)
}

async function retry(fn, ms = 12000) {
  const end = Date.now() + ms
  let last
  do {
    try {
      const value = await fn()
      if (value) return value
    } catch (error) { last = error }
    await pause(200)
  } while (Date.now() < end)
  throw last ?? Error('La vista esperada no apareció después de ' + ms + ' ms')
}

async function webdriver(method, path, payload) {
  const response = await fetch(endpoint + path, {
    method,
    ...(payload === undefined ? {} : { headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(payload) }),
    signal: AbortSignal.timeout(12000),
  })
  const { value } = await response.json()
  if (!response.ok) throw Error(JSON.stringify(value))
  return value
}

async function nativeDriver() {
  // The WebKitGTK driver launches the Rust executable with its real GTK/WebKit window.
  await retry(() => webdriver('GET', '/status'))
  const session = await webdriver('POST', '/session', {
    capabilities: { alwaysMatch: {
      browserName: 'wry',
      'tauri:options': { application: resolve(application), args: ['--health-review'] },
    } },
  })
  const base = '/session/' + session.sessionId
  return {
    execute: script => webdriver('POST', base + '/execute/sync', { script: 'return (' + script + ')', args: [] }),
    screenshot: () => webdriver('GET', base + '/screenshot'),
    size: () => webdriver('POST', base + '/window/rect', { x: 0, y: 0, width: +width, height: +height }),
    close: () => webdriver('DELETE', base),
    capabilities: session.capabilities,
  }
}

async function webview2() {
  const target = await retry(async () => (await (await fetch(endpoint + '/json/list')).json()).find(p => p.type === 'page'))
  const socket = new WebSocket(target.webSocketDebuggerUrl)
  await new Promise((resolve, reject) => {
    socket.addEventListener('open', resolve, { once: true })
    socket.addEventListener('error', reject, { once: true })
  })
  let sequence = 0
  const calls = new Map()
  socket.addEventListener('message', ({ data }) => {
    const packet = JSON.parse(data)
    if (packet.id) calls.get(packet.id)?.(packet)
  })
  async function send(method, params={}) {
    const id = ++sequence
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        calls.delete(id)
        reject(Error('WebView2 no respondió a ' + method))
      }, 10000)
      calls.set(id, message => {
        clearTimeout(timer)
        calls.delete(id)
        if (message.error) reject(Error(message.error.message))
        else resolve(message.result)
      })
      socket.send(JSON.stringify({ id, method, params }))
    })
  }
  const execute = async expression => {
    const value = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true })
    if (value.exceptionDetails) throw Error(value.exceptionDetails.exception?.description ?? value.exceptionDetails.text)
    return value.result.value
  }
  return {
    execute,
    screenshot: async () => (await send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: false })).data,
    size: async () => {
      // WebView2 continues to render in the native Tauri window. Set its client CSS viewport.
      await send('Emulation.setDeviceMetricsOverride', { width: +width, height: +height, deviceScaleFactor: 1, mobile: false })
    },
    close: () => socket.close(),
    capabilities: await send('Browser.getVersion'),
  }
}

const view = await (engine === 'webkitgtk' ? nativeDriver() : webview2())
await mkdir(directory, { recursive: true })
const metrics = { engine, capabilities: view.capabilities, pages: {} }
const selected = name => 'document.querySelector(".shell").dataset.view === ' + JSON.stringify(name)
const execute = body => view.execute('(() => {' + body + '})()')
const wait = condition => retry(() => view.execute(condition)).catch(error => {
  throw Error(condition + ' · ' + error.message, { cause: error })
})
const click = (selector, title) => execute(
  'const nodes = [...document.querySelectorAll(' + JSON.stringify(selector) + ')]; const target = nodes.find(el => '
  + (title ? 'el.textContent.trim() === ' + JSON.stringify(title) : 'true') + '); if (!target) return false; target.click(); return true;'
)
async function navigate(label, name) {
  assert.equal(await click('nav button', label), true, label)
  await wait(selected(name))
}
function dbus(method, ...args) {
  execFileSync('dbus-send', [
    '--session', '--print-reply', '--dest=dev.krauser.volt.Audit', '/org/freedesktop/UPower',
    'dev.krauser.volt.Audit.' + method, ...args,
  ])
}
const repair = 'document.querySelector(".feedback.error")?.textContent.includes("UPower")'

async function checkIconPicker(theme) {
  const trigger = '.device-card[open] .icon-trigger'
  const menu = '.icon-options:popover-open'
  assert.equal(await click(trigger), true)
  await wait('Boolean(document.querySelector(' + JSON.stringify(menu) + '))')
  const layout = await execute(`
    const popup = document.querySelector('.icon-options:popover-open');
    const panel = popup.getBoundingClientRect();
    const workspace = document.querySelector('.workspace').getBoundingClientRect();
    return {
      height: panel.height,
      inside: panel.top >= workspace.top && panel.bottom <= workspace.bottom
        && panel.left >= workspace.left && panel.right <= workspace.right,
      rowHeights: Array.from(popup.querySelectorAll('button'), button => button.getBoundingClientRect().height),
      labels: Array.from(popup.querySelectorAll('button'), button => button.textContent.trim()),
    };
  `)
  assert.deepEqual(layout.labels, ['Según dispositivo', 'Mando', 'Mouse', 'Teclado', 'Audífonos', 'Otro'])
  assert.equal(layout.inside, true, JSON.stringify(layout))
  assert.ok(layout.height <= 160 && layout.rowHeights.every(height => height >= 30 && height <= 36), JSON.stringify(layout))
  await capture(theme + '-selector-iconos')
  await execute("document.activeElement.dispatchEvent(new KeyboardEvent('keydown', {key: 'Escape', bubbles: true}));")
  await wait('Boolean(document.activeElement.matches(' + JSON.stringify(trigger) + ') && !document.querySelector(' + JSON.stringify(menu) + '))')
  assert.equal(await click(trigger), true)
  assert.equal(await click(menu + ' button', 'Mando'), true)
  await wait('!document.querySelector(' + JSON.stringify(menu) + ')')
  assert.equal(await click(trigger), true)
  assert.equal(await view.execute("document.querySelector('.icon-options [aria-pressed=true]').textContent.trim()"), 'Mando')
  assert.equal(await click(menu + ' button', 'Según dispositivo'), true)
}

async function capture(name) {
  await pause(280)
  metrics.pages[name] = await execute(`
    const surfaces = {};
    for (const selector of [':root', 'body', '.shell', '.sidebar', '.window-bar', '.workspace', '.card', '.device-card', '.icon-options:popover-open']) {
      const element = document.querySelector(selector);
      if (!element) continue;
      const cs = getComputedStyle(element), box = element.getBoundingClientRect();
      surfaces[selector] = {
        background: cs.backgroundColor, color: cs.color, border: cs.borderColor, radius: cs.borderRadius,
        shadow: cs.boxShadow, overflow: cs.overflow, font: cs.fontFamily,
        box: [box.x, box.y, box.width, box.height]
      };
    }
    return {
      viewport: [innerWidth, innerHeight], screen: [screen.width, screen.height], dpr: devicePixelRatio,
      horizontalOverflow: document.documentElement.scrollWidth > innerWidth,
      fonts: document.fonts.check('13px "Segoe UI"'),
      support: {
        colorMix: CSS.supports('color', 'color-mix(in srgb, red, blue)'),
        backdrop: CSS.supports('backdrop-filter', 'blur(2px)'),
        intrinsic: CSS.supports('container-type', 'inline-size'),
      },
      svgCount: document.querySelectorAll('svg').length, surfaces
    };
  `)
  assert.equal(metrics.pages[name].horizontalOverflow, false, name)
  await writeFile(join(directory, name + '.png'), Buffer.from(await view.screenshot(), 'base64'))
}

try {
  await wait('Boolean(window.__TAURI_INTERNALS__ && document.querySelector("[data-view=health]"))')
  await view.size()
  await wait('innerWidth >= 360 && innerHeight >= 420')
  if (engine === 'webkitgtk') {
    await click('button', 'Mis dispositivos')
    await wait('document.querySelector(".health-group")?.textContent.includes("69 %")')
    await wait('document.querySelector("#health-internal")?.parentElement.querySelectorAll(".health-card").length === 2')
    await navigate('Dispositivos', 'devices')
    await wait('document.querySelectorAll(".device-card").length === 3')
    assert.equal(await view.execute('document.querySelector(".device-grid").textContent.includes("Batería interna")'), false)
    await navigate('Salud de batería', 'health')
    dbus('Change', 'double:66', 'uint32:0')
    await wait('document.querySelector("#health-internal")?.parentElement.textContent.includes("66 %")')
    execFileSync('dbus-send', [
      '--session', '--print-reply', '--dest=org.freedesktop.login1', '/org/freedesktop/login1',
      'dev.krauser.volt.Audit.Sleep', 'boolean:true',
    ])
    await wait('!document.querySelector("#health-internal")?.parentElement.textContent.includes("Carga del sistema")')
    execFileSync('dbus-send', [
      '--session', '--print-reply', '--dest=org.freedesktop.login1', '/org/freedesktop/login1',
      'dev.krauser.volt.Audit.Sleep', 'boolean:false',
    ])
    dbus('Change', 'double:65', 'uint32:0')
    await wait('document.querySelector("#health-internal")?.parentElement.textContent.includes("65 %")')
    dbus('Remove')
    await wait('document.querySelector("#health-internal")?.parentElement.textContent.includes("Batería principal")')
    dbus('Available', 'boolean:false')
    await wait(repair)
    dbus('Available', 'boolean:true')
    dbus('Change', 'double:64', 'uint32:0')
    await wait('document.querySelector("#health-internal")?.parentElement.textContent.includes("64 %") && !(' + repair + ')')
    await click('button', 'Ejemplos simulados')
  }

  for (const [theme, label] of [['light', 'Claro'], ['dark', 'Oscuro']]) {
    await navigate('Ajustes', 'settings')
    await wait('Boolean(document.querySelector(".settings-layout"))')
    assert.equal(await click('button', label), true)
    await wait('document.querySelector(".shell").dataset.theme === ' + JSON.stringify(theme))
    await capture(theme + '-ajustes')

    await navigate('Dispositivos', 'devices')
    await wait('document.querySelectorAll(".device-card").length === 3')
    await capture(theme + '-dispositivos-desconectados')
    assert.equal(await click('.device-card-summary'), true)
    await wait('Boolean(document.querySelector(".device-card[open]"))')
    await capture(theme + '-tarjeta-desplegada')
    await checkIconPicker(theme)

    await navigate('Añadir dispositivo', 'discover')
    await wait('Boolean(document.querySelector(".discover .empty"))')
    await capture(theme + '-anadir-vacio')

    await navigate('Salud de batería', 'health')
    await wait('document.querySelector("#health-internal")?.parentElement.textContent.includes("Batería en buen estado")')
    await capture(theme + '-salud')

    await navigate('Ajustes', 'settings')
    await wait('Boolean(document.querySelector(".settings-details summary"))')
    assert.equal(await click('.settings-details summary', 'Historial'), true)
    assert.equal(await click('button', 'Abrir historial'), true)
    await wait(selected('history'))
    await wait('Boolean(document.querySelector(".workspace svg"))')
    await capture(theme + '-historial')

    if (engine === 'webkitgtk') {
      dbus('Available', 'boolean:false')
      await wait(repair)
      await capture(theme + '-error-upower')
      dbus('Available', 'boolean:true')
      await wait('!(' + repair + ')')
    }
  }
} finally {
  await writeFile(join(directory, 'render.json'), JSON.stringify(metrics, null, 2))
  await view.close()
}
