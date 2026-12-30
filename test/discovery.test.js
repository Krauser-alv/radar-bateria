import test from 'node:test'
import assert from 'node:assert/strict'
import {discoveryGroups,matchesDiscovery,transportGroup} from '../src/discovery.js'

const row=(id,source,connection,level='unknown',details={})=>({
  id, name:'Periférico del mismo modelo',category:'controller',source,connection,level,...details
})
const settings=(tracked=[],devices={})=>({tracked,devices})

test('local discovery filters preserve transport and accept names, aliases and manufacturer',()=>{
  const device={...row('pad','xinput','usb'),manufacturer:'Microsoft'}
  assert.equal(transportGroup(device),'xinput')
  assert.equal(matchesDiscovery(device,'xinput','microsoft periferico'),true)
  assert.equal(matchesDiscovery(device,'usb','microsoft'),false)
  assert.equal(matchesDiscovery(device,'all','estudio aguja',['Estudio Águja']),true)
  assert.equal(matchesDiscovery(device,'all','missing',[]),false)
})

test('discovery keeps equally named devices, prefers an OS-linked reading and honors existing IDs',()=>{
  const first=row('bt:1','ble','bluetooth',{percent:0})
  const second=row('bt:2','ble','bluetooth',{percent:64})
  const linked=row('hid:1','hid','bluetooth','unknown',{related_id:first.id})
  const slot=row('xinput:0','xinput','wireless',{tier:2})
  const snapshot={devices:[first,second,slot],discovery:[linked]}
  const visible=discoveryGroups(snapshot,settings())
  assert.deepEqual(visible.compatible.map(item=>item.id),[first.id,second.id,slot.id])
  assert.equal(visible.compatible[0].status,'battery')
  assert.deepEqual(visible.other,[])
  const retained=discoveryGroups(snapshot,settings([linked.id]))
  assert.deepEqual(retained.registered.map(item=>item.id),[linked.id])
  assert.ok(!retained.compatible.some(item=>item.id===first.id))
})

test('a verified HID alias keeps calibration if its peer has no battery reading',()=>{
  const peer=row('bt:1','bluetooth_windows','bluetooth')
  const linked=row('hid:1','hid','bluetooth','unknown',{related_id:peer.id,calibration:true})
  const snapshot={devices:[],discovery:[peer,linked]}
  const groups=discoveryGroups(snapshot,settings())
  assert.deepEqual(groups.other.map(item=>item.id),[linked.id])
  assert.equal(groups.other[0].status,'calibration')
})

test('receiver presence, suspected sleep, unknown and manual capability are distinct',()=>{
  const receiver=row('rx','logitech_g733','usb_receiver')
  const noBattery=row('hid:1','hid','usb')
  const configurable=row('hid:2','hid','usb','unknown',{calibration:true})
  const unknown=row('bt:3','bluetooth_windows','bluetooth')
  const offline=row('saved','ble','bluetooth')
  const snapshot={devices:[receiver],discovery:[noBattery,configurable,unknown],known_devices:[offline]}
  const groups=discoveryGroups(snapshot,settings(['saved']))
  assert.deepEqual(groups.other.map(item=>item.status),['manual_only','calibration','no_reading','receiver'])
  assert.equal(groups.registered[0].status,'disconnected')
  assert.ok(groups.other.every(item=>item.level==='unknown'))
  snapshot.devices=[{...receiver,level:{percent:78}}]
  assert.equal(discoveryGroups(snapshot,settings()).compatible[0].id,'rx')
})

test('discovery respects the resolved reading and keeps detected transport for a manual entry',()=>{
  const hardware=row('usb:1','hid','usb')
  const saved=row(hardware.id,'manual','manual',{percent:20})
  const resolve=reading=>discoveryGroups({devices:[reading],discovery:[hardware]},settings([hardware.id])).registered
  const [fallback]=resolve(saved)
  assert.equal(fallback.connection,'usb')
  assert.equal(fallback.source,'manual')
  const actual=resolve({...hardware,source:'windows_hid',level:{percent:0}})
  assert.equal(actual.length,1)
  assert.deepEqual(actual[0].level,{percent:0})
  assert.equal(actual[0].source,'windows_hid')
})

test('hidden devices can return and registered devices do not count as new',()=>{
  const mouse=row('usb:1','windows_hid','usb',{percent:71})
  const snapshot={devices:[mouse],known_devices:[mouse]}
  const hidden=discoveryGroups(snapshot,settings([mouse.id],{[mouse.id]:{hidden:true}}))
  assert.ok(hidden.compatible[0].hidden)
  assert.equal(hidden.compatible[0].id,mouse.id)
  const saved=discoveryGroups(snapshot,settings([mouse.id]))
  assert.deepEqual(saved.compatible,[])
  assert.deepEqual(saved.other,[])
  assert.equal(saved.registered[0].id,mouse.id)
})

test('bulk add uses only new compatible identities, including zero and distinct same-name devices',()=>{
  const a=row('a','ble','bluetooth',{percent:0})
  const b=row('b','xinput','wireless',{tier:0})
  const devices=[a,b,{...a,id:'hidden'},{...a,id:'saved'},row('c','hid','usb'),{...a,id:'internal',category:'internal'}]
  const {addable}=discoveryGroups({devices,discovery:[a]},settings(['saved','hidden'],{hidden:{hidden:true}}))
  assert.deepEqual(addable.map(d=>d.id),['a','b'])
  assert.deepEqual(discoveryGroups({devices},settings(null)).addable,[])
})

test('Linux UPower readings exclude hidden, duplicate HID and internal devices from Add all',()=>{
  const keyboard=row('upower:k','upower','bluetooth',{percent:100})
  const headset=row('upower:h','upower','usb',{percent:81})
  const hidden={...keyboard,id:'upower:hidden'}
  const alias=row('hid:k','linux_hid','usb','unknown',{related_id:keyboard.id})
  const devices=[keyboard,headset,hidden,{...keyboard,id:'BAT0',category:'internal'}]
  const snapshot={devices,discovery:[alias]}
  const prefs=settings([hidden.id],{[hidden.id]:{hidden:true}})
  const groups=discoveryGroups(snapshot,prefs)
  assert.deepEqual(groups.addable.map(d=>d.id),[keyboard.id,headset.id])
  assert.ok(groups.compatible.some(d=>d.id===hidden.id && d.hidden))
  assert.equal(groups.other.length,0)
  prefs.tracked.push(keyboard.id,headset.id)
  assert.deepEqual(discoveryGroups(snapshot,prefs).addable,[])
})

test('empty query returns all matching devices regardless of filter',()=>{
  const device=row('pad','xinput','usb')
  assert.equal(matchesDiscovery(device,'all','',[]),true)
  assert.equal(matchesDiscovery(device,'all','   ',[]),true)
  assert.equal(matchesDiscovery(device,'xinput','',[]),true)
})

test('USB filter matches only USB transport devices',()=>{
  const usb=row('u1','hid','usb')
  const bt=row('b1','ble','bluetooth')
  const xin=row('x1','xinput','wireless')
  assert.equal(matchesDiscovery(usb,'usb','',[]),true)
  assert.equal(matchesDiscovery(bt,'usb','',[]),false)
  assert.equal(matchesDiscovery(xin,'usb','',[]),false)
})

test('Bluetooth filter matches only Bluetooth transport devices',()=>{
  const usb=row('u1','hid','usb')
  const bt=row('b1','ble','bluetooth')
  const xin=row('x1','xinput','wireless')
  assert.equal(matchesDiscovery(usb,'bluetooth','',[]),false)
  assert.equal(matchesDiscovery(bt,'bluetooth','',[]),true)
  assert.equal(matchesDiscovery(xin,'bluetooth','',[]),false)
})

test('accent normalization matches query with and without diacritics',()=>{
  const device={...row('p1','hid','usb'),name:'Estudio Águja'}
  assert.equal(matchesDiscovery(device,'all','estudio aguja',[]),true)
  assert.equal(matchesDiscovery(device,'all','Estudio Águja',[]),true)
  assert.equal(matchesDiscovery(device,'all','estudio aguja',[]),true)
})

test('hidden devices are preserved in groups and can be shown',()=>{
  const mouse=row('m1','hid','usb',{percent:50})
  const snapshot={devices:[mouse],known_devices:[]}
  const hidden=discoveryGroups(snapshot,settings([mouse.id],{[mouse.id]:{hidden:true}}))
  assert.ok(hidden.compatible[0].hidden)
  assert.equal(hidden.compatible[0].id,mouse.id)
})
