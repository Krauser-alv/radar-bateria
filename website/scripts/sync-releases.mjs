import { readFile, writeFile, rename } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
import { resolve } from 'node:path'

const owner = 'Krauser-alv'
const repo = 'radar-bateria'
const project = `https://github.com/${owner}/${repo}`
const api = `https://api.github.com/repos/${owner}/${repo}/releases`
const versionPattern = /^v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-([\w.-]+))?$/
const checksumPattern = /^SHA256SUMS(?:-(?:Portable|Linux))?\.txt$/
const target = fileURLToPath(new URL('../src/releases.json', import.meta.url))

export function publishedAsset(raw, tag) {
  if (!raw || raw.state !== 'uploaded' || !/^[\w.-]+$/.test(raw.name)) return false
  return raw.browser_download_url === `${project}/releases/download/${tag}/${raw.name}`
}

export function parseChecksums(text) {
  const hashes = new Map()
  for (const row of text.split(/\r?\n/)) {
    const match = row.trim().match(/^([0-9a-f]{64})\s+\*?([\w.-]+)$/i)
    if (!match) continue
    const [, digest, name] = match
    const hash = digest.toLowerCase()
    if (hashes.has(name) && hashes.get(name) !== hash) throw Error(`Huellas discordantes para ${name}.`)
    hashes.set(name, hash)
  }
  return hashes
}

function packageInfo(name, version) {
  const prefix = `Radar-de-Bateria-${version}-`
  if (!name.startsWith(prefix)) return null
  const filename = name.slice(prefix.length)
  const windows = filename.match(/^Windows-(x64|arm64)-(Setup\.exe|Portable\.exe|Portable\.zip)$/i)
  if (windows) {
    const formats = { 'setup.exe': 'setup', 'portable.exe': 'portable-exe', 'portable.zip': 'portable-zip' }
    return { platform: 'windows', arch: windows[1].toLowerCase(), format: formats[windows[2].toLowerCase()] }
  }
  const linux = filename.match(/^Linux-(x86_64|aarch64)\.(deb|rpm|appimage)$/i)
  if (linux) return { platform: 'linux', arch: linux[1].toLowerCase(), format: linux[2].toLowerCase() }
  return null
}

// Render notes as Vue text nodes. Discard arbitrary URLs, images and HTML from Markdown.
export function plainNotes(markdown) {
  return String(markdown ?? '').slice(0, 24000).split(/\r?\n/).map(line => {
    const kind = /^#{1,6}\s/.test(line) ? 'heading' : /^\s*[-*]\s/.test(line) ? 'bullet' : 'paragraph'
    const text = line.replace(/^#{1,6}\s+|^\s*[-*]>?\s+/g, '')
      .replace(/!\[[^\]]*\]\([^)]*\)/g, '')
      .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1')
      .replace(/<[^>]*>/g, '').replace(/\*\*|`/g, '').trim()
    return { kind, text }
  }).filter(entry => entry.text && entry.text !== '·')
}

export async function normalizeReleases(rows, getChecksums) {
  const releases = []
  for (const raw of rows) {
    const version = raw.tag_name?.match(versionPattern)
    if (raw.draft || !version || !Number.isFinite(Date.parse(raw.published_at))
      || raw.html_url !== `${project}/releases/tag/${raw.tag_name}` || !Array.isArray(raw.assets)) continue
    const official = raw.assets.filter(asset => publishedAsset(asset, raw.tag_name))
    const hashes = new Map()
    for (const file of official.filter(asset => checksumPattern.test(asset.name))) {
      for (const [name, hash] of parseChecksums(await getChecksums(file))) {
        if (hashes.has(name) && hashes.get(name) !== hash) throw Error(`Huellas discordantes para ${name}.`)
        hashes.set(name, hash)
      }
    }
    const assets = []
    for (const file of official) {
      const info = packageInfo(file.name, raw.tag_name.slice(1))
      if (!info || !Number.isSafeInteger(file.size) || file.size <= 0) continue
      const published = file.digest?.match(/^sha256:([a-f0-9]{64})$/i)?.[1]?.toLowerCase()
      const manifest = hashes.get(file.name)
      if (manifest && published && manifest !== published) throw Error(`La huella de GitHub no coincide con el manifiesto de ${file.name}.`)
      assets.push({ ...info, file: file.name, url: file.browser_download_url, bytes: file.size, sha256: manifest ?? published ?? null })
    }
    releases.push({
      version: raw.tag_name.slice(1), title: String(raw.name || raw.tag_name),
      url: raw.html_url, date: raw.published_at, preview: Boolean(raw.prerelease || version[4]),
      notes: plainNotes(raw.body), assets,
    })
  }
  const versions = releases.sort((a, b) => Date.parse(b.date) - Date.parse(a.date))
  const stable = versions.filter(v => !v.preview && v.assets.length).sort((a, b) => {
    const left = a.version.split('.').map(Number)
    const right = b.version.split('.').map(Number)
    return right[0] - left[0] || right[1] - left[1] || right[2] - left[2]
  })[0]
  if (!stable) throw Error('La consulta no produjo una versión estable con archivos oficiales.')
  return { stable: stable.version, versions }
}

async function request(url, { token, accept = 'application/vnd.github+json' } = {}) {
  const response = await fetch(url, {
    headers: { accept, ...(token ? { authorization: `Bearer ${token}` } : {}) },
    signal: AbortSignal.timeout(20000),
  })
  if (!response.ok) throw Error(`HTTP ${response.status} al consultar GitHub Releases.`)
  return response
}

async function fetchPublicReleases() {
  const releases = []
  for (let page = 1; ; page += 1) {
    const response = await request(`${api}?per_page=100&page=${page}`, { token: process.env.GITHUB_TOKEN })
    const rows = await response.json()
    if (!Array.isArray(rows)) throw Error('Respuesta inválida al listar publicaciones.')
    releases.push(...rows)
    if (rows.length < 100) return releases
  }
}

async function sync() {
  try {
    const rows = await fetchPublicReleases()
    const data = await normalizeReleases(rows, async file => {
      const response = await request(file.browser_download_url, { accept: 'text/plain' })
      return response.text()
    })
    await writeFile(target + '.tmp', JSON.stringify(data, null, 2) + '\n')
    await rename(target + '.tmp', target)
    console.log(`Versión estable ${data.stable}. ${data.versions.length} publicaciones sincronizadas.`)
  } catch (error) {
    const cached = JSON.parse(await readFile(target, 'utf8').catch(() => '{}'))
    if (process.argv.includes('--strict') || !cached.stable) throw error
    console.warn(`Se conserva el catálogo válido ${cached.stable}. ${error.message}`)
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await sync()
