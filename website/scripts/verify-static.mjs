import assert from 'node:assert/strict'
import { access, readFile } from 'node:fs/promises'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const dist = fileURLToPath(new URL('../dist/', import.meta.url))
const base = process.env.RADAR_WEBSITE_BASE || '/radar-bateria/'
const catalog = JSON.parse(await readFile(new URL('../src/releases.json', import.meta.url), 'utf8'))
const stable = catalog.versions.find(release => release.version === catalog.stable)
for (const language of ['es', 'en']) {
  const html = await readFile(join(dist, language, 'index.html'), 'utf8')
  assert.match(html, new RegExp(`<html lang="${language}">`))
  assert.equal((html.match(/<h1\b/g) || []).length, 1)
  assert.match(html, /<main id="contenido"/)
  assert.match(html, /<title>Radar de Batería/)
  assert.match(html, /application\/ld\+json/)
  assert.match(html, /hreflang="es"/)
  assert.match(html, /hreflang="en"/)
  assert.match(html, /Content-Security-Policy/)
  const faq = html.match(/<section id="faq"[\s\S]*?<\/section>/)?.[0] ?? ''
  assert.equal((faq.match(/<details\b/g) ?? []).length, 5)
  assert.match(html, /releases\/download\/v\d+\.\d+\.\d+\//)
  assert.match(html, /class="showcase-tabs" role="tablist"/)
  assert.match(html, language === 'es' ? /Radar, adaptado a ti/ : /Radar, tailored to you/)
  assert.doesNotMatch(html, /class="candidate-status"|images-1\.2\.0\/|__review-downloads\//)
  assert.match(html, language === 'es' ? /Todos los sistemas/ : /All systems/)
  assert.equal((html.match(/class="package-card/g) ?? []).length, stable.assets.length)
  for (const asset of stable.assets) assert.ok(html.includes(asset.url), 'Missing official download: ' + asset.file)
  assert.match(html, language === 'es' ? /Prueba el aspecto de Radar/ : /Preview Radar/)
  assert.match(html, /name="preview-palette"/)
  assert.match(html, /name="preview-mode"/)
  assert.doesNotMatch(html, /160\s*MB/i)
  const ids = [...html.matchAll(/\bid="([^"]+)"/g)].map(match => match[1])
  assert.equal(ids.length, new Set(ids).size, 'Duplicate HTML IDs')
  for (const [, href] of html.matchAll(/\bhref="(#[^"]+)"/g)) {
    assert.ok(ids.includes(href.slice(1)), `Missing anchor ${href}`)
  }
  for (const [, image] of html.matchAll(/(<img\b[^>]*>)/g)) {
    assert.match(image, /\balt="[^"]*"/)
    assert.match(image, /\bwidth="\d+"/)
    assert.match(image, /\bheight="\d+"/)
  }
  const paths=[...html.matchAll(/\b(?:src|href)="([^"#]+)"/g)].map(match=>match[1])
  for(const [,srcset] of html.matchAll(/\bsrcset="([^"]+)"/g)){
    for(const candidate of srcset.split(',')) paths.push(candidate.trim().split(/\s+/)[0])
  }
  const social = html.match(/<meta property="og:image" content="([^"]+)"/)?.[1]
  assert.ok(social?.endsWith('/images-1.3.0/' + (language === 'en' ? 'en/' : '') + 'social-radar-' + language + '.png'))
  assert.equal(html.match(/<meta name="twitter:image" content="([^"]+)"/)?.[1], social)
  assert.match(html, /name="twitter:card" content="summary_large_image"/)
  assert.match(html, /name="twitter:image:alt"[^>]+1\.3\.0/)
  const socialPath = new URL(social).pathname
  const socialFile = socialPath.slice(socialPath.indexOf('images-'))
  const card = await readFile(join(dist, socialFile))
  assert.equal(card.readUInt32BE(16), 1200)
  assert.equal(card.readUInt32BE(20), 630)
  assert.match(html, /og:image:alt[^>]+1\.3\.0/)
  paths.push(socialPath)
  for (const path of paths) {
    if (!path.startsWith(base)) continue
    const relative = path.slice(base.length)
    if (relative.startsWith('images-')) {
      assert.equal(relative.split('/')[1] === 'en', language === 'en', 'Wrong screenshot language: ' + path)
    }
    await access(join(dist, relative.endsWith('/') ? relative + 'index.html' : relative))
  }
  console.log(`${language} · prerendered content, SEO, anchors, labels and asset references validated`)
}
const modernBig = [
  'hero-light', 'hero-dark',
  'windows-devices-light', 'windows-devices-dark',
  'windows-health-light', 'windows-health-dark',
  'windows-history-light', 'windows-history-dark',
  'windows-settings-light', 'windows-settings-dark',
  'windows-overlay-light', 'windows-overlay-dark',
  ...['titanium', 'blue', 'violet'].flatMap(palette => ['light', 'dark'].map(mode => `windows-devices-${palette}-${mode}`)),
]
for (const language of ['es', 'en']) {
  const directory = language === 'en' ? 'en' : ''
  for (const base of modernBig) {
    for (const suffix of ['.webp', '-small.webp']) await access(join(dist, 'images-1.3.0', directory, base + suffix))
  }
  await access(join(dist, 'images-1.3.0', directory, 'social-radar-' + language + '.png'))
}
await assert.rejects(access(join(dist, 'images-1.2.0')))
await access(join(dist, 'robots.txt'))
await access(join(dist, 'sitemap.xml'))
const latest=JSON.parse(await readFile(join(dist,'data','latest.json'),'utf8'))
const releases=JSON.parse(await readFile(join(dist,'data','releases.json'),'utf8'))
assert.equal(latest.schemaVersion,1)
assert.equal(releases.schemaVersion,1)
assert.equal(latest.stable,releases.stable)
assert.deepEqual(latest.release,releases.versions.find(v=>v.version===latest.stable))
console.log('Metadatos públicos de versiones validados')
