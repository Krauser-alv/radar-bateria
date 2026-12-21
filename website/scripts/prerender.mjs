import { mkdir, readFile, writeFile } from 'node:fs/promises'
import { createHash } from 'node:crypto'
import { fileURLToPath } from 'node:url'
import { render } from '../.ssr/entry-server.js'
import { writeReleaseData } from './release-data.mjs'

const fromWebsite = path => new URL(path, import.meta.url)
const template = await readFile(fromWebsite('../dist/index.html'), 'utf8')
const site = new URL(process.env.RADAR_WEBSITE_URL || (await render('es')).site).href
const escape = value => String(value).replaceAll('&', '&amp;').replaceAll('"', '&quot;').replaceAll('<', '&lt;').replaceAll('>', '&gt;')
const supported = ['es', 'en']
const themeScript=await readFile(fromWebsite('../public/theme.js'),'utf8')
const themeHash=createHash('sha256').update(themeScript).digest('base64')
const csp = "default-src 'self'; script-src 'self' 'sha256-"+themeHash+"'; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none';"

const locations = [
  { path: '', language: 'es' },
  { path: 'es/', language: 'es' },
  { path: 'en/', language: 'en' },
]

for (const { path, language } of locations) {
  const { html, title, description, version, images } = await render(language)
  const canonical = new URL(`${language}/`, site).href
  const ogImage = new URL(`${images}social-radar-${language}.png`, site).href
  const structured = {
    '@context': 'https://schema.org',
    '@type': 'SoftwareApplication',
    name: 'Radar de Batería',
    operatingSystem: 'Windows 10, Windows 11, Linux',
    softwareVersion: version,
    applicationCategory: 'UtilitiesApplication',
    description,
    url: canonical,
    image: ogImage,
    offers: { '@type': 'Offer', price: '0', priceCurrency: 'USD' },
  }
  const seo = [
    `<meta http-equiv="Content-Security-Policy" content="${escape(csp)}">`,
    `<title>${escape(title)}</title>`,
    `<meta name="description" content="${escape(description)}">`,
    `<link rel="canonical" href="${canonical}">`,
    ...supported.map(code => `<link rel="alternate" hreflang="${code}" href="${new URL(`${code}/`, site).href}">`),
    `<link rel="alternate" hreflang="x-default" href="${site}">`,
    '<meta property="og:type" content="website">',
    '<meta property="og:site_name" content="Radar de Batería">',
    `<meta property="og:locale" content="${language === 'es' ? 'es_MX' : 'en_US'}">`,
    `<meta property="og:locale:alternate" content="${language === 'es' ? 'en_US' : 'es_MX'}">`,
    `<meta property="og:url" content="${canonical}">`,
    `<meta property="og:title" content="${escape(title)}">`,
    `<meta property="og:description" content="${escape(description)}">`,
    `<meta property="og:image" content="${ogImage}">`,
    '<meta property="og:image:width" content="1200">',
    '<meta property="og:image:height" content="630">',
    `<meta property="og:image:alt" content="${language === 'es' ? 'Logo de Radar y captura del panel de Dispositivos' : 'Radar logo and Devices dashboard'}">`,
    '<meta name="twitter:card" content="summary_large_image">',
    `<meta name="twitter:title" content="${escape(title)}">`,
    `<meta name="twitter:description" content="${escape(description)}">`,
    `<meta name="twitter:image" content="${ogImage}">`,
    `<script type="application/ld+json">${JSON.stringify(structured).replaceAll('<', '\\u003c')}</script>`,
  ].join('\n')
  const page = template.replace('<html lang="es">', `<html lang="${language}">`)
    .replace(/<!-- SEO:START -->[\s\S]*?<!-- SEO:END -->/, () => seo)
    .replace(/<script src="[^"]+theme\.js"><\/script>/,()=>`<script>${themeScript}</script>`)
    .replace('<!-- APP -->', () => html)
  await mkdir(fromWebsite(`../dist/${path}`), { recursive: true })
  await writeFile(fromWebsite(`../dist/${path}index.html`), page)
}

const sitemap = supported.map(language => {
  const links = supported.map(code => `<xhtml:link rel="alternate" hreflang="${code}" href="${new URL(`${code}/`, site).href}"/>`).join('')
  return `<url><loc>${new URL(`${language}/`, site).href}</loc>${links}<xhtml:link rel="alternate" hreflang="x-default" href="${site}"/></url>`
}).join('\n')
await writeFile(fromWebsite('../dist/sitemap.xml'), `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">\n${sitemap}\n</urlset>\n`)
await writeFile(fromWebsite('../dist/robots.txt'), `User-agent: *\nAllow: /\nSitemap: ${new URL('sitemap.xml', site).href}\n`)
await writeFile(fromWebsite('../dist/.nojekyll'), '')
const catalog=JSON.parse(await readFile(fromWebsite('../src/releases.json'),'utf8'))
await writeReleaseData(catalog,fileURLToPath(fromWebsite('../dist/data/')))

const commit = process.env.CF_PAGES_COMMIT_SHA
if (commit && /^[a-f0-9]{40}$/.test(commit)) {
  await writeFile(fromWebsite('../dist/data/commit.txt'), commit)
}
