import assert from 'node:assert/strict'
import {readFileSync,readdirSync,statSync} from 'node:fs'
import {extname,join} from 'node:path'

const dist=new URL('../../dist/',import.meta.url)
const allowed=new Set(['.html','.js','.css','.ico','.png','.svg','.woff2'])
const markers=[
  'discover.review_label','review_discovery','discovery-review','discovery_scene',
  'Escenario de revisión con datos ficticios','Review scenario with simulated data',
  'Review Battery Source','review:source-transition','Review Bluetooth Headphones','review:receiver-waiting',
  'Volt-1.2-review-large','--app-review','--health-review',
  '--redesign-review','Volt-1.3-hardware-review','review_mic','redesign.review_mic',
]

const assets=readdirSync(dist,{recursive:true,withFileTypes:true}).filter(entry=>!entry.isDirectory())
assert.ok(assets.some(entry=>entry.name==='index.html'))
for(const asset of assets){
  assert.ok(asset.isFile() && allowed.has(extname(asset.name)),`Unexpected production asset: ${asset.name}`)
  const data=readFileSync(join(asset.parentPath,asset.name))
  for(const marker of [...markers,'SQLite format 3']) assert.ok(!data.includes(marker),`${asset.name}: ${marker}`)
}
for(const binary of process.argv.slice(2)){
  assert.ok(statSync(binary).isFile())
  const data=readFileSync(binary)
  for(const marker of markers) assert.ok(!data.includes(marker),`${binary}: ${marker}`)
}
console.log(`Verified ${assets.length} production assets and ${process.argv.length-2} native binaries`)
