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
function parseNoteLines(lines) {
  return lines.map(line => {
    const kind = /^#{1,6}\s/.test(line) ? 'heading' : /^\s*[-*]\s/.test(line) ? 'bullet' : 'paragraph'
    const text = line.replace(/^#{1,6}\s+|^\s*[-*]>?\s+/g, '')
      .replace(/!\[[^\]]*\]\([^)]*\)/g, '')
      .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1')
      .replace(/<[^>]*>/g, '').replace(/\*\*|`/g, '').trim()
    return { kind, text }
  }).filter(entry => entry.text && entry.text !== '·')
}

export function plainNotes(markdown) {
  return parseNoteLines(String(markdown ?? '').slice(0, 24000).split(/\r?\n/))
}

// Bilingual release bodies keep Spanish first and English after a "## English" heading.
export function localizedNotes(markdown) {
  const lines = String(markdown ?? '').slice(0, 24000).split(/\r?\n/)
  const separator = lines.findIndex(line => /^\s*#{1,6}\s+English\s*$/.test(line))
  if (separator < 0) return { notes: parseNoteLines(lines) }
  const notes = parseNoteLines(lines.slice(0, separator))
  const notesEn = parseNoteLines(lines.slice(separator + 1))
  return notesEn.length ? { notes, notesEn } : { notes }
}

export async function normalizeReleases(rows, getChecksums) {
  if(!Array.isArray(rows)) throw Error('La lista de publicaciones está incompleta.')
  const releases = []
  for (const raw of rows) {
    const version = raw.tag_name?.match(versionPattern)
    if (raw.draft || !version) continue
    if (!Number.isFinite(Date.parse(raw.published_at))
      || raw.html_url !== `${project}/releases/tag/${raw.tag_name}` || !Array.isArray(raw.assets)) {
      throw Error('Ficha incompleta para '+raw.tag_name+'.')
    }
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
    const { notes, notesEn } = localizedNotes(raw.body)
    releases.push({
      version: raw.tag_name.slice(1), title: String(raw.name || raw.tag_name),
      url: raw.html_url, date: raw.published_at, preview: Boolean(raw.prerelease || version[4]),
      notes, ...(notesEn ? { notesEn } : {}), assets,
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

export function validateRefresh(previous, next) {
  if(!previous?.stable) return next
  const old=previous.stable.split('.').map(Number)
  const current=next.stable.split('.').map(Number)
  const order=current[0]-old[0]||current[1]-old[1]||current[2]-old[2]
  if(order<0)throw Error('La respuesta retrocede a una versión estable anterior.')
  if(order===0){
    const existing=previous.versions.find(v=>v.version===previous.stable)?.assets??[]
    const fresh=next.versions.find(v=>v.version===next.stable)?.assets??[]
    if(existing.some(file=>!fresh.some(asset=>asset.file===file.file))){
      throw Error('Faltan archivos previamente publicados en la versión estable. Revisa el catálogo.')
    }
  }
  return next
}

export async function refreshCatalog({destination,getRows,getChecksums,strict=false}) {
  const previous=JSON.parse(await readFile(destination,'utf8').catch(()=>'{}'))
  try {
    const data=validateRefresh(previous,await normalizeReleases(await getRows(),getChecksums))
    await writeFile(destination+'.tmp',JSON.stringify(data,null,2)+'\n')
    await rename(destination+'.tmp',destination)
    return {data,updated:true}
  } catch (error) {
    if(strict||!previous.stable)throw error
    return {data:previous,updated:false,error}
  }
}

async function sync() {
  const result=await refreshCatalog({destination:target,getRows:fetchPublicReleases,
    getChecksums:async file=>(await request(file.browser_download_url,{accept:'text/plain'})).text(),
    strict:process.argv.includes('--strict')})
  if(result.updated)console.log(`Versión estable ${result.data.stable}. ${result.data.versions.length} publicaciones sincronizadas.`)
  else console.warn(`Se conserva el catálogo válido ${result.data.stable}. ${result.error.message}`)
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await sync()
