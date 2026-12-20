import test from 'node:test'
import assert from 'node:assert/strict'
import { mkdtemp, readFile } from 'node:fs/promises'
import { join } from 'node:path'
import { tmpdir } from 'node:os'
import { publicReleaseData, writeReleaseData } from './release-data.mjs'

const catalog=JSON.parse(await readFile(new URL('../src/releases.json',import.meta.url),'utf8'))
test('both public JSON resources refer to the same version and exact assets',async()=>{
  const data=publicReleaseData(catalog)
  assert.equal(data.latest.schemaVersion,1)
  assert.equal(data.releases.schemaVersion,1)
  assert.equal(data.latest.stable,catalog.stable)
  assert.deepEqual(data.latest.release,catalog.versions.find(v=>v.version===catalog.stable))
  const dir=await mkdtemp(join(tmpdir(),'radar-meta-'))
  await writeReleaseData(catalog,dir)
  for(const [name,document] of Object.entries(data)){
    assert.deepEqual(JSON.parse(await readFile(join(dir,name+'.json'),'utf8')),document)
  }
})
test('a catalog without its stable packages fails generation',()=>{
  assert.throws(()=>publicReleaseData({stable:'1.2.0',versions:[]}))
  assert.throws(()=>publicReleaseData({stable:'1.2.0',versions:[{version:'1.2.0',preview:false,assets:[]}]}))
})
