import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { createReadStream } from 'node:fs'
import { readFile, stat } from 'node:fs/promises'
import { basename, join, resolve } from 'node:path'
import { createServer } from 'vite'

// This fixture is served only by this explicitly invoked loopback review server.
// Production builds continue to import the checked-in official catalog.
const directory = process.env.RADAR_PREVIEW_PACKAGES
if (!directory) throw Error('Set RADAR_PREVIEW_PACKAGES to the verified local candidate directory.')
const root = resolve(directory)
const version = '1.3.0'
const base = '/radar-bateria/'
const route = base + '__review-downloads/'
const original = JSON.parse(await readFile(new URL('../src/releases.json', import.meta.url), 'utf8'))
const previous = original.versions.find(release => release.version === '1.2.3')
assert.ok(previous, 'The 1.2.3 catalog is required to identify the six candidate formats.')
const checksums = new Map((await readFile(join(root, 'SHA256SUMS.txt'), 'utf8'))
  .trim().split(/\r?\n/).map(line => {
    const match = line.match(/^([a-f0-9]{64})\s+((?:Windows|Linux)\/[\w.-]+)$/i)
    assert.ok(match, 'Invalid candidate manifest entry')
    return [basename(match[2]), { digest: match[1].toLowerCase(), relative: match[2] }]
  }))
const files = new Map()
const assets = []
for (const previousAsset of previous.assets) {
  const file = previousAsset.file.replace(previous.version, version)
  const checksum = checksums.get(file)
  assert.ok(checksum, 'Missing candidate ' + file)
  const fullPath = join(root, checksum.relative)
  const info = await stat(fullPath)
  assert.ok(info.isFile() && info.size > 0)
  const hash = createHash('sha256')
  for await (const chunk of createReadStream(fullPath)) hash.update(chunk)
  assert.equal(hash.digest('hex'), checksum.digest, 'Candidate checksum mismatch: ' + file)
  const url = route + file
  files.set(url, { fullPath, file, bytes: info.size })
  assets.push({ ...previousAsset, file, url, bytes: info.size, sha256: checksum.digest })
}
assert.equal(assets.length, 6)
const candidate = {
  version, title: 'Radar de Batería 1.3.0', url: '#descargas',
  date: new Date().toISOString(), preview: false, assets, notes: [],
}
const fixture = { stable: version, localPreview: true, versions: [candidate, ...original.versions.filter(release => release.version !== version)] }
const server = await createServer({
  server: { host: '127.0.0.1', port: 4180, strictPort: true },
  appType: 'custom',
  plugins: [{
    name: 'local-candidate-review',
    enforce: 'pre',
    load(id) {
      if (id.replaceAll('\\', '/').endsWith('/src/releases.json')) return JSON.stringify(fixture)
    },
    configureServer(vite) {
      vite.middlewares.use(async (req, res, next) => {
        const pathname = new URL(req.url, 'http://localhost').pathname
        if (pathname.startsWith(route)) {
          const asset = files.get(pathname)
          if (!asset || !['GET', 'HEAD'].includes(req.method)) { res.statusCode = 404; res.end(); return }
          res.setHeader('Content-Type', 'application/octet-stream')
          res.setHeader('Content-Disposition', 'attachment; filename="' + asset.file + '"')
          res.setHeader('Content-Length', asset.bytes)
          res.setHeader('Cache-Control', 'no-store')
          if (req.method === 'HEAD') { res.end(); return }
          const stream = createReadStream(asset.fullPath)
          res.on('close', () => stream.destroy())
          stream.on('error', () => res.destroy())
          stream.pipe(res)
          return
        }
        if (![base, base + 'es/', base + 'en/'].includes(pathname)) { next(); return }
        try {
          const language = pathname === base + 'en/' ? 'en' : 'es'
          const { render } = await vite.ssrLoadModule('/src/entry-server.ts')
          const page = await render(language)
          const template = (await readFile(new URL('../index.html', import.meta.url), 'utf8'))
            .replace('<html lang="es">', '<html lang="' + language + '">')
            .replace('<!-- APP -->', () => page.html)
            .replace('</head>', '<meta name="robots" content="noindex, nofollow"></head>')
          const html = await vite.transformIndexHtml(pathname, template)
          res.setHeader('Content-Type', 'text/html; charset=utf-8')
          res.setHeader('Cache-Control', 'no-store')
          res.end(html)
        } catch (error) {
          vite.ssrFixStacktrace(error)
          next(error)
        }
      })
    },
  }],
})
await server.listen()
console.log('Radar 1.3.0 local catalog: six verified candidate files')
server.printUrls()
