import test from 'node:test'
import assert from 'node:assert/strict'
import { packagesFor, platformDownload, selectedDownload } from '../src/download-selection.ts'

const setup={platform:'windows',format:'setup',file:'Setup.exe'}
const portable={platform:'windows',format:'portable-zip',file:'Portable.zip'}
const deb={platform:'linux',format:'deb',file:'Radar.deb'}
const rpm={platform:'linux',format:'rpm',file:'Radar.rpm'}
const appimage={platform:'linux',format:'appimage',file:'Radar.AppImage'}
const assets=[appimage,portable,rpm,deb,setup]

test('Windows starts with the installer and an explicit portable choice wins',()=>{
  assert.equal(selectedDownload(assets,'windows',''),setup)
  assert.equal(selectedDownload(assets,'windows',portable.file),portable)
})
test('switching platforms removes the other platform recommendation',()=>{
  assert.equal(selectedDownload(assets,'linux',setup.file),null)
  assert.equal(selectedDownload(assets,'linux',''),null)
  assert.equal(selectedDownload(assets,'linux',rpm.file),rpm)
  assert.equal(selectedDownload(assets,'windows',rpm.file),null)
  assert.equal(selectedDownload(assets,'windows',''),setup)
})
test('Linux offers distribution formats without assuming the preferred package',()=>{
  assert.deepEqual(packagesFor(assets,'linux'),[deb,rpm,appimage])
  assert.equal(selectedDownload(assets,'linux',''),null)
})
test('no compatible file or unsupported platform never yields an unrelated download',()=>{
  assert.equal(selectedDownload([deb],'windows',''),null)
  assert.equal(selectedDownload([setup],'linux',''),null)
  assert.equal(selectedDownload(assets,'macos',''),null)
  assert.equal(selectedDownload(assets,'',''),null)
  assert.equal(selectedDownload(assets,'windows','missing.exe'),null)
  for(const system of ['ios','android','unknown',null]) assert.equal(platformDownload(system),'')
  assert.equal(platformDownload('macos'),'macos')
  assert.equal(platformDownload('linux'),'linux')
})
test('a later portable asset becomes selectable in the same published catalog',()=>{
  assert.deepEqual(packagesFor([setup],'windows'),[setup])
  assert.deepEqual(packagesFor([setup,portable],'windows'),[setup,portable])
  assert.equal(selectedDownload([setup,portable],'windows',portable.file),portable)
})
