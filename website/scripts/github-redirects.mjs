import { createHash } from 'node:crypto'
import { writeFile } from 'node:fs/promises'
import { render } from '../.ssr/entry-server.js'

// This step runs only on GitHub Pages, after the regular site build.
const { site } = await render('es')
for (const path of ['', 'es/', 'en/']) {
  const language = path === 'en/' ? 'en' : 'es'
  const { title, images } = await render(language)
  const target = new URL(path, site).href
  const image = new URL(images + 'social-radar-' + language + '.png', site).href
  const script = `location.replace(${JSON.stringify(target)} + location.search + location.hash)`
  const hash = createHash('sha256').update(script).digest('base64')
  const label = language === 'en' ? 'Visit the official website' : 'Visita la página oficial'
  const html = `<!doctype html>
<html lang="${language}">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'sha256-${hash}'; base-uri 'none'">
  <title>${title}</title>
  <link rel="canonical" href="${target}">
  <meta property="og:url" content="${target}">
  <meta property="og:title" content="${title}">
  <meta property="og:image" content="${image}">
  <script>${script}</script>
  <noscript><meta http-equiv="refresh" content="0;url=${target}"></noscript>
</head>
<body><a href="${target}">${label} · Radar de Batería</a></body>
</html>
`
  await writeFile(new URL('../dist/' + path + 'index.html', import.meta.url), html)
}
