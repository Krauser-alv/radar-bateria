import test from 'node:test'
import assert from 'node:assert/strict'
import { packagesFor, platformDownload, recommendedDownload } from '../src/download-selection.ts'

const setup={platform:'windows',format:'setup',file:'Setup.exe'}
const portableExe={platform:'windows',format:'portable-exe',file:'Portable.exe'}
const portableZip={platform:'windows',format:'portable-zip',file:'Portable.zip'}
const deb={platform:'linux',format:'deb',file:'Radar.deb'}
const rpm={platform:'linux',format:'rpm',file:'Radar.rpm'}
const appimage={platform:'linux',format:'appimage',file:'Radar.AppImage'}
const assets=[appimage,portableZip,rpm,deb,setup,portableExe]

test('all systems immediately list the six available packages in platform order',()=>{
  assert.deepEqual(packagesFor(assets,''),[setup,portableExe,portableZip,deb,rpm,appimage])
  assert.deepEqual(packagesFor(assets,'windows'),[setup,portableExe,portableZip])
  assert.deepEqual(packagesFor(assets,'linux'),[deb,rpm,appimage])
  assert.deepEqual(packagesFor(assets,'macos'),[])
})

test('the recommended hero download is the Windows installer when available',()=>{
  assert.equal(recommendedDownload(assets,'windows'),setup)
  assert.equal(recommendedDownload([portableExe,deb],'windows'),portableExe)
  for(const platform of ['linux','macos','']) assert.equal(recommendedDownload(assets,platform),null)
})

test('missing files and new uploads are reflected without unrelated recommendations',()=>{
  assert.deepEqual(packagesFor([setup],'windows'),[setup])
  assert.deepEqual(packagesFor([setup,portableZip],'windows'),[setup,portableZip])
  assert.deepEqual(packagesFor([deb],'windows'),[])
  assert.equal(recommendedDownload([deb],'windows'),null)
})

test('detected platforms are retained; unknown and mobile visitors see all systems',()=>{
  for(const platform of ['windows','linux','macos']) assert.equal(platformDownload(platform),platform)
  for(const platform of ['ios','android','unknown',null]) assert.equal(platformDownload(platform),'')
})
