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
  assert.ok((html.match(/class="accordion"/g) || []).length >= 22)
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
  for (const [, path] of html.matchAll(/\b(?:src|srcset|href)="([^"#]+)"/g)) {
    if (!path.startsWith(base)) continue
    const relative = path.slice(base.length)
    await access(join(dist, relative.endsWith('/') ? relative + 'index.html' : relative))
  }
  console.log(`${language} · prerendered content, SEO, anchors, labels and asset references validated`)
}
await access(join(dist, 'robots.txt'))
await access(join(dist, 'sitemap.xml'))
