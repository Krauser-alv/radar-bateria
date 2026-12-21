import assert from 'node:assert/strict'
import { access, readFile } from 'node:fs/promises'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const dist = fileURLToPath(new URL('../dist/', import.meta.url))
const base = process.env.RADAR_WEBSITE_BASE || '/radar-bateria/'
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
  assert.equal((faq.match(/<details\b/g) ?? []).length, 6)
  assert.match(html, /releases\/download\/v\d+\.\d+\.\d+\//)
  assert.match(html, /class="showcase-tabs" role="tablist"/)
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
  assert.ok(social?.endsWith('/social-radar-' + language + '.png'))
  paths.push(new URL(social).pathname)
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
await access(join(dist, 'robots.txt'))
await access(join(dist, 'sitemap.xml'))
const latest=JSON.parse(await readFile(join(dist,'data','latest.json'),'utf8'))
const releases=JSON.parse(await readFile(join(dist,'data','releases.json'),'utf8'))
assert.equal(latest.schemaVersion,1)
assert.equal(releases.schemaVersion,1)
assert.equal(latest.stable,releases.stable)
assert.deepEqual(latest.release,releases.versions.find(v=>v.version===latest.stable))
console.log('Metadatos públicos de versiones validados')
