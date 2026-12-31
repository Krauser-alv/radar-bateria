import test from 'node:test'
import assert from 'node:assert/strict'
import { normalizeReleases, parseChecksums, plainNotes, localizedNotes, publishedAsset,refreshCatalog } from './sync-releases.mjs'
import { readFile,mkdtemp,writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { tmpdir } from 'node:os'

const origin = 'https://github.com/Krauser-alv/radar-bateria'
const checksum = 'ab'.repeat(32)
const other = 'cd'.repeat(32)
const asset = (version, name, extra = {}) => ({
  name, state: 'uploaded', size: 123456,
  browser_download_url: `${origin}/releases/download/v${version}/${name}`,
  ...extra,
})
const filename = version => `Radar-de-Bateria-${version}-Windows-x64-Setup.exe`
const release = (version, extra = {}) => ({
  tag_name: 'v' + version, name: version, published_at: '2026-01-01T00:00:00Z',
  html_url: `${origin}/releases/tag/v${version}`,
  body: '## Notes\n- Entry',
  assets: [asset(version, filename(version), {digest: 'sha256:' + checksum})],
  ...extra,
})

test('catalog excludes drafts and selects the latest semantic stable version', async () => {
  const data = await normalizeReleases([
    release('2.0.0', {draft: true}), release('1.3.0-rc.1', {prerelease: true}),
    release('1.9.0'), release('1.10.0'),
  ], async () => '')
  assert.equal(data.stable, '1.10.0')
  assert.equal(data.versions.length, 3)
  assert.ok(data.versions.find(v => v.version === '1.3.0-rc.1').preview)
})
test('only exact official asset URLs are trusted', () => {
  assert.equal(publishedAsset(asset('1.1.0', filename('1.1.0')), 'v1.1.0'), true)
  for (const url of ['https://github.com.evil.test/file', 'https://github.com/even/other/download', 'javascript:alert(1)']) {
    assert.equal(publishedAsset(asset('1.1.0', filename('1.1.0'), {browser_download_url:url}), 'v1.1.0'), false)
  }
})
test('all three SHA-256 manifests are associated with their actual filenames', async () => {
  const v = '1.1.0'
  const filenames = [filename(v), 'Radar-de-Bateria-1.1.0-Windows-x64-Portable.zip', 'Radar-de-Bateria-1.1.0-Linux-x86_64.deb']
  const manifests = ['SHA256SUMS.txt', 'SHA256SUMS-Portable.txt', 'SHA256SUMS-Linux.txt']
  const data = await normalizeReleases([release(v, {
    assets: [...filenames.map(name => asset(v, name)), ...manifests.map(name => asset(v, name))],
  })], async file => checksum + ' *' + filenames[manifests.indexOf(file.name)])
  assert.equal(data.versions[0].assets.length, 3)
  assert.ok(data.versions[0].assets.every(a => a.sha256 === checksum))
})
test('conflicting published and manifest hashes reject the refresh', async () => {
  const v = '1.1.0'
  const r = release(v)
  r.assets.push(asset(v, 'SHA256SUMS.txt'))
  await assert.rejects(normalizeReleases([r], async () => other + ' ' + filename(v)), /no coincide/)
  assert.throws(() => parseChecksums(checksum + ' f.exe\n' + other + ' f.exe'))
})
test('Markdown input is converted to text and never used as HTML', () => {
  const notes = plainNotes('## Heading\n- [click](javascript:bad)\n<img src=x onerror=bad>\n![evil](https://evil.test/a)')
  assert.deepEqual(notes, [{kind:'heading',text:'Heading'},{kind:'bullet',text:'click'}])
})
test('bilingual release bodies keep Spanish and English notes separate', async () => {
  const notes = localizedNotes('## Novedades\n\nTexto en español.\n\n## English\n\nEnglish text.\n- English point')
  assert.deepEqual(notes, {
    notes: [{kind:'heading',text:'Novedades'},{kind:'paragraph',text:'Texto en español.'}],
    notesEn: [{kind:'paragraph',text:'English text.'},{kind:'bullet',text:'English point'}],
  })
  assert.equal('notesEn' in localizedNotes('Solo texto en español.'), false)
  const data = await normalizeReleases([release('1.3.1', {
    body: 'Texto en español.\n\n## English\n\nEnglish text.',
  })], async () => '')
  assert.deepEqual(data.versions[0].notes, [{kind:'paragraph',text:'Texto en español.'}])
  assert.deepEqual(data.versions[0].notesEn, [{kind:'paragraph',text:'English text.'}])
})
test('committed snapshot provides the official stable packages and valid SHA-256 syntax', async () => {
  const data = JSON.parse(await readFile(new URL('../src/releases.json', import.meta.url), 'utf8'))
  assert.ok(data.versions.some(r => r.version === data.stable && !r.preview))
  for (const v of data.versions) for (const a of v.assets) {
    assert.equal(a.url, `${origin}/releases/download/v${v.version}/${a.file}`)
    if (a.sha256) assert.match(a.sha256, /^[a-f0-9]{64}$/)
  }
})

test('incomplete catalog preserves the last valid file; strict deployment rejects it',async()=>{
  const directory=await mkdtemp(join(tmpdir(),'radar-sync-'))
  const destination=join(directory,'releases.json')
  const previous=await normalizeReleases([release('1.1.0')],async()=>'')
  const old=JSON.stringify(previous)
  await writeFile(destination,old)
  const getRows=async()=>[release('1.1.0',{assets:[]})]
  const result=await refreshCatalog({destination,getRows,getChecksums:async()=>''})
  assert.equal(result.updated,false)
  assert.equal(await readFile(destination,'utf8'),old)
  await assert.rejects(refreshCatalog({destination,getRows,getChecksums:async()=>'',strict:true}))
  assert.equal(await readFile(destination,'utf8'),old)
})

test('a subsequently uploaded official portable is added without changing the stable tag',async()=>{
  const directory=await mkdtemp(join(tmpdir(),'radar-sync-'))
  const destination=join(directory,'releases.json')
  const previous=await normalizeReleases([release('1.1.0')],async()=>'')
  await writeFile(destination,JSON.stringify(previous))
  const newer=release('1.1.0')
  newer.assets.push(asset('1.1.0','Radar-de-Bateria-1.1.0-Windows-x64-Portable.zip',{digest:'sha256:'+other}))
  const getRows=async()=>[newer]
  const result=await refreshCatalog({destination,getRows,getChecksums:async()=>'',strict:true})
  assert.ok(result.updated)
  assert.equal(result.data.stable,'1.1.0')
  assert.equal(result.data.versions[0].assets.length,2)
  assert.deepEqual(JSON.parse(await readFile(destination,'utf8')),result.data)
})
