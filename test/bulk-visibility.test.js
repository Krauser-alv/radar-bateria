import test from 'node:test'
import assert from 'node:assert/strict'
import {discoveryGroups} from '../src/discovery.js'

for(const [source,connection] of [['logitech_g733','usb_receiver'],['ble','bluetooth_le'],['xinput','usb'],['linux_hid','usb'],['upower','bluetooth']]){
  test('Pending and bulk add across visibility and tracking - '+source,()=>{
    const levels=source==='xinput'?[{tier:0},{tier:1},{tier:2},{tier:3},'unknown']:[{percent:0},{percent:50},{percent:100},'unknown']
    for(const level of levels) for(const hidden of [true,false]) for(const tracked of [[],['a'],null]){
      const d={id:'a',source,connection,level,category:source==='xinput'?'controller':'headset'}
      const g=discoveryGroups({discovery:[d,d],devices:[d]}, {tracked,devices:{a:{hidden}}})
      const available=!hidden && tracked?.length===0
      const context=JSON.stringify({level,hidden,tracked})
      assert.equal(g.pending,Number(available),context)
      assert.deepEqual(g.addable.map(x=>x.id),available && level!=='unknown'?['a']:[],context)
    }
  })
}


test('wired XInput remains eligible while confirmed cable-only accessories stay informational',()=>{
  const controller={id:'pad',name:'Xbox',category:'controller',source:'xinput',connection:'wired',level:'wired'}
  const cableOnly={id:'keyboard',name:'USB keyboard',category:'keyboard',source:'hid',connection:'usb',level:'wired',calibration:true}
  const snapshot={devices:[controller,cableOnly]}
  const settings={tracked:[],devices:{}}
  const initial=discoveryGroups(snapshot,settings)
  assert.deepEqual(initial.addable.map(d=>d.id),['pad'])
  assert.equal(initial.pending,1)
  assert.equal(initial.other[0].status,'wired')
  settings.tracked=['pad','keyboard']
  const tracked=discoveryGroups(snapshot,settings)
  assert.equal(tracked.pending,0)
  assert.deepEqual(tracked.registered.map(d=>d.id),['pad','keyboard'])
  const unplugged=discoveryGroups({devices:[{...controller,level:{tier:0}}],known_devices:[cableOnly]},settings)
  assert.equal(unplugged.pending,0)
  assert.deepEqual(unplugged.registered.map(d=>d.id),['pad','keyboard'])
  assert.deepEqual(unplugged.registered[0].level,{tier:0})
  assert.equal(unplugged.registered[1].status,'disconnected')
})
