import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { join, resolve } from 'node:path'
import { mkdir } from 'node:fs/promises'

const require = createRequire(join(resolve(process.env.RADAR_AUDIT_MODULES ?? '.'), 'package.json'))
const { chromium } = require('playwright-core')
const browser = await chromium.launch({ executablePath: process.env.RADAR_BROWSER_EXECUTABLE, args: ['--disable-gpu', '--no-first-run'] })
const base = process.env.RADAR_AUDIT_URL ?? 'http://127.0.0.1:4180/radar-bateria/'
const local = process.env.RADAR_AUDIT_CATALOG === 'local'
const output = process.env.RADAR_AUDIT_OUTPUT
if (output) await mkdir(output, { recursive: true })
const wait = ms => new Promise(resolve => setTimeout(resolve, ms))
const suffixes = ['Setup.exe', 'Portable.exe', 'Portable.zip', '.deb', '.rpm', '.AppImage']
const widths = local ? [320, 390, 768, 1366, 1920] : [1366]
const results = []
let testedDownloads = false

async function verifyPicture(locator, language, name, mode, full = false) {
  await locator.scrollIntoViewIfNeeded()
  const url = await locator.evaluate(async image => {
    await image.decode()
    return image.currentSrc
  })
  assert.ok(url.includes('/images-1.3.0/' + (language === 'en' ? 'en/' : '') + name + '-' + mode), url)
  if (language === 'es') assert.ok(!url.includes('/en/'), url)
  if (full) assert.ok(!url.includes('-small.webp'), url)
}

async function verifyDialog(page, trigger, language, name, mode, width) {
  await trigger.click()
  const dialog = page.locator('dialog[open]')
  const image = dialog.locator('img')
  await verifyPicture(image, language, name, mode, true)
  assert.equal(await dialog.locator('.dialog-close').evaluate(node => node === document.activeElement), true)
  if (name !== 'windows-overlay') {
    assert.equal(await image.evaluate(node => node.naturalWidth), 1200)
    await dialog.locator('.dialog-toolbar .button').click()
    if (width < 1200) assert.ok(await dialog.locator('.dialog-image-scroll').evaluate(node => node.scrollWidth > node.clientWidth))
  }
  await page.keyboard.press('Escape')
  await dialog.waitFor({ state: 'hidden' })
  assert.equal(await trigger.evaluate(node => node === document.activeElement), true)
}

async function checkDownloads(page, language, width, colorScheme) {
  const select = page.locator('.download-fields select')
  const cards = page.locator('.package-card')
  const hero = page.locator('.hero-actions .button-primary')
  const current = await select.inputValue()
  assert.equal(current, width < 600 ? '' : 'windows')
  if (current === 'windows') {
    assert.equal(await cards.count(), 3)
    await select.focus()
    await page.keyboard.press('Home')
    assert.equal(await select.inputValue(), '')
  }
  await select.selectOption('')
  assert.equal(await cards.count(), 6)
  assert.equal(await page.locator('.download-group').count(), 2)
  assert.equal(await hero.getAttribute('href'), '#descargas')
  assert.match(await page.locator('.download-meta').textContent(), local ? /1\.3\.0/ : /1\.2\.3/)
  const links = await cards.locator('.download-action').evaluateAll(links => links.map(link => ({ href: link.getAttribute('href'), title: link.title })))
  for (const suffix of suffixes) assert.ok(links.some(link => link.href.endsWith(suffix)), suffix)
  assert.equal(links.every(link => link.href.includes(local ? '__review-downloads/' : '/releases/download/v1.2.3/')), true)
  for (const card of await cards.all()) {
    assert.ok((await card.locator('.package-size').textContent()).includes('MB'))
    assert.match(await card.locator('.download-detail code').textContent(), /^[a-f0-9]{64}$/)
  }
  const summary = cards.first().locator('summary')
  await summary.focus()
  await page.keyboard.press('Enter')
  assert.equal(await cards.first().locator('details').getAttribute('open'), '')
  await page.keyboard.press('Enter')
  if (output && [390, 1366].includes(width) && language === 'es') {
    await page.locator('.download-panel').screenshot({ path: join(output, 'downloads-' + (local ? 'local-' : 'official-') + colorScheme + '-' + width + '.png') })
  }
  if (local && !testedDownloads) {
    for (const link of links) {
      const response = await page.request.head(new URL(link.href, base).href)
      assert.equal(response.status(), 200)
      assert.ok(Number(response.headers()['content-length']) > 0)
      assert.ok(response.headers()['content-disposition'].includes(link.title))
    }
    const target = page.locator('.download-action').filter({ hasText: language === 'es' ? 'Descargar' : 'Download' }).first()
    const [download] = await Promise.all([page.waitForEvent('download'), target.click()])
    assert.ok(download.suggestedFilename().endsWith('Setup.exe'))
    await download.cancel()
    testedDownloads = true
  }
  const origin = await page.evaluate(() => performance.timeOrigin)
  await select.selectOption('linux')
  assert.equal(await cards.count(), 3)
  assert.ok((await cards.locator('.download-action').evaluateAll(links => links.map(link => link.href))).every(href => /\.(deb|rpm|AppImage)$/.test(href)))
  assert.equal(await hero.getAttribute('href'), '#descargas')
  await select.selectOption('windows')
  assert.equal(await cards.count(), 3)
  assert.ok((await hero.getAttribute('href')).endsWith('Setup.exe'))
  await select.selectOption('macos')
  assert.equal(await cards.count(), 0)
  assert.ok(await page.locator('.download-empty').isVisible())
  assert.equal(await hero.getAttribute('href'), '#descargas')
  await page.locator('.download-empty button').click()
  assert.equal(await cards.count(), 6)
  assert.equal(await page.evaluate(() => performance.timeOrigin), origin)
  assert.equal(await select.inputValue(), '')
}

try {
  for (const language of ['es', 'en']) {
    for (const colorScheme of ['light', 'dark']) {
      for (const width of widths) {
        const context = await browser.newContext({ viewport: { width, height: 850 }, locale: language, colorScheme, reducedMotion: 'reduce', acceptDownloads: true })
        await context.addInitScript(mobile => {
          const platform = mobile ? 'Linux' : 'Windows'
          Object.defineProperty(navigator, 'platform', { value: platform, configurable: true })
          Object.defineProperty(navigator, 'userAgentData', { value: { platform }, configurable: true })
          Object.defineProperty(navigator, 'userAgent', { value: mobile ? 'Linux; Android 16' : 'Windows NT 10.0', configurable: true })
        }, width < 600)
        const page = await context.newPage()
        const errors = []
        const failures = []
        const requests = []
        page.on('pageerror', error => errors.push(error.message))
        page.on('requestfailed', request => failures.push(request.url()))
        page.on('request', request => requests.push(request.url()))
        await page.goto(base + language + '/', { waitUntil: 'networkidle' })
        assert.equal(await page.locator('html').getAttribute('lang'), language)
        assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true)
        assert.equal(await page.locator('.hero h1').textContent(), language === 'es' ? 'Toda tu batería, siempre a la vista.' : 'All your battery levels, always in sight.')
        await verifyPicture(page.locator('.hero-window img'), language, 'hero', colorScheme)
        await verifyPicture(page.locator('.hero-overlay img'), language, 'windows-overlay', colorScheme)
        if (!local) {
          const og=await page.locator('meta[property="og:image"]').getAttribute('content')
          assert.ok(og.endsWith('/images-1.3.0/' + (language === 'en' ? 'en/' : '') + 'social-radar-' + language + '.png'))
          assert.equal(await page.locator('meta[name="twitter:image"]').getAttribute('content'), og)
          assert.match(await page.locator('meta[property="og:image:alt"]').getAttribute('content'), /1\.3\.0/)
        }
        await checkDownloads(page, language, width, colorScheme)
        const tabs = page.locator('.showcase-tabs')
        await tabs.locator('#preview-devices').focus()
        await page.keyboard.press('ArrowRight')
        assert.equal(await tabs.locator('#preview-health').getAttribute('aria-selected'), 'true')
        for (const view of ['health', 'devices', 'history', 'settings', 'overlay']) {
          await tabs.locator('#preview-' + view).click()
          await verifyPicture(page.locator('.showcase-image img'), language, 'windows-' + view, colorScheme)
        }
        await verifyDialog(page, page.locator('.showcase-caption button'), language, 'windows-overlay', colorScheme, width)

        const section = page.locator('.appearance')
        const shown = section.locator('img.appearance-image:not(.appearance-pending)')
        const enlarge = section.locator('.appearance-caption button')
        await enlarge.scrollIntoViewIfNeeded()
        await page.waitForFunction(() => !document.querySelector('.appearance-caption button').disabled)
        await verifyPicture(shown, language, 'windows-devices-titanium', colorScheme)
        const loadedVariants = new Set(requests.filter(url => /windows-devices-(titanium|blue|violet)-/.test(url)).map(url => url.replace('-small.webp', '.webp')))
        assert.ok(loadedVariants.size <= 2, 'No eager loading of all palette combinations')
        const palette = name => section.locator('input[name="preview-palette"][value="' + name + '"]')
        const mode = name => section.locator('input[name="preview-mode"][value="' + name + '"]')
        await palette('titanium').focus()
        await page.keyboard.press('ArrowRight')
        await page.waitForFunction(current => document.querySelector('.appearance-image:not(.appearance-pending)').getAttribute('src').includes('blue-' + current), colorScheme)
        assert.equal(await palette('blue').isChecked(), true)
        const opposite = colorScheme === 'light' ? 'dark' : 'light'
        await mode(colorScheme).focus()
        await page.keyboard.press(colorScheme === 'light' ? 'ArrowRight' : 'ArrowLeft')
        await page.waitForFunction(current => document.querySelector('.appearance-image:not(.appearance-pending)').getAttribute('src').includes('blue-' + current), opposite)
        await palette('violet').click()
        await page.waitForFunction(current => document.querySelector('.appearance-image:not(.appearance-pending)').getAttribute('src').includes('violet-' + current), opposite)
        await verifyDialog(page, enlarge, language, 'windows-devices-violet', opposite, width)
        assert.equal(await page.locator('html').getAttribute('data-theme'), 'system')
        assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true)
        assert.equal(await page.locator('img').evaluateAll(images => images.every(image => !image.complete || image.naturalWidth > 0)), true)
        assert.ok(requests.every(url => !url.includes('/images-1.2.0/')))
        assert.deepEqual(errors, [])
        assert.ok(failures.every(url => !url.includes('/images-1.3.0/')), failures.join(','))
        results.push({ language, colorScheme, width, catalog: local ? 'local' : 'official', formats: 6, images: true, keyboard: true, overflow: false })
        console.log(JSON.stringify(results.at(-1)))
        await context.close()
      }
    }
  }

  // Slow and failed requests must never replace the last decoded selection.
  const context = await browser.newContext({ viewport: { width: 390, height: 850 }, locale: 'es', colorScheme: 'light' })
  const page = await context.newPage()
  await page.goto(base + 'es/', { waitUntil: 'networkidle' })
  const appearance = page.locator('.appearance')
  const shown = appearance.locator('.appearance-image:not(.appearance-pending)')
  await appearance.scrollIntoViewIfNeeded()
  await page.waitForFunction(() => !document.querySelector('.appearance-caption button').disabled)
  const palette = name => appearance.locator('input[name="preview-palette"][value="' + name + '"]')
  const mode = name => appearance.locator('input[name="preview-mode"][value="' + name + '"]')
  await page.route('**/windows-devices-blue-light*.webp', async route => { await wait(500); await route.continue().catch(() => {}) })
  await palette('blue').click()
  assert.match(await shown.getAttribute('src'), /titanium-light/)
  await mode('dark').click()
  await palette('violet').click()
  await page.waitForFunction(() => document.querySelector('.appearance-image:not(.appearance-pending)').getAttribute('src').includes('violet-dark'))
  await wait(600)
  assert.match(await shown.getAttribute('src'), /violet-dark/)
  await page.unrouteAll({ behavior: 'wait' })
  await page.route('**/images-1.3.0/en/windows-devices-violet-dark*.webp', route => route.abort())
  await page.locator('.language-switch a').filter({ hasText: 'EN' }).click()
  await appearance.locator('.appearance-error').waitFor()
  assert.equal(await shown.getAttribute('lang'), 'es')
  assert.match(await appearance.locator('.appearance-status').textContent(), /Violet · Dark · Devices · Español/)
  await page.unrouteAll({ behavior: 'wait' })
  await appearance.locator('.appearance-error button').click()
  await page.waitForFunction(() => document.querySelector('.appearance-image:not(.appearance-pending)').getAttribute('lang') === 'en')
  await context.close()
  console.log('Rapid changes and cross-language network failure/retry passed.')
} finally {
  await browser.close()
}
console.log('Browser checks passed: ' + results.length)
