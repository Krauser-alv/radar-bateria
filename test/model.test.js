import assert from 'node:assert/strict'
import test from 'node:test'
import {chargeScore, csv, defaults, defaultTheme, isSelectable, levelText, parseTheme, samples, selected, tone} from '../src/model.js'

test('tier gauges follow the native scale without displaying a percentage',()=>{
  assert.deepEqual([0,1,2,3].map(tier=>chargeScore({tier})),[5,35,65,100])
  assert.equal(chargeScore({percent:0}),0)
  assert.equal(chargeScore('unknown'),undefined)
  assert.equal(chargeScore({tier:4}),undefined)
  for(const tier of [0,1,2,3]) assert.doesNotMatch(levelText({tier}),/%/)
})

test('the active selector retains unchecked devices and rejects saved stale readings',()=>{
  const settings=defaults()
  settings.profiles[0].excluded=['demo:0']
  const now=100
  const devices=samples(15).map((d,i)=>({...d,at:i<2?now:0}))
  const active=devices.filter(d=>isSelectable(d,settings,now))
  assert.equal(active.length,2)
  assert.deepEqual(active.filter(d=>!settings.profiles[0].excluded.includes(d.id)).map(d=>d.id),['demo:1'])
  settings.devices['demo:1']={hidden:true}
  assert.equal(devices.filter(d=>isSelectable(d,settings,now)).length,1)
})
test('selection is reversible without dropping other widget IDs',()=>{
  assert.deepEqual(selected(['a','b'],'b',true),['a','b'])
  assert.deepEqual(selected(selected(['a','b'],'b',false),'c',true),['a','c'])
})
test('Xbox critical, zero percent, cable, and unknown are distinct',()=>{
  assert.equal(levelText({tier:0}),'Crítica')
  assert.equal(levelText({percent:0}),'0 %')
  assert.equal(levelText('wired'),'Por cable')
  assert.equal(levelText('unknown'),'Sin lectura')
})
test('battery colors include the 20 and 40 percent boundaries',()=>{
  for(const [percent,color] of [[0,'critical'],[20,'critical'],[21,'low'],[40,'low'],[41,'good']]){
    assert.equal(tone({level:{percent}}),color)
  }
  assert.equal(tone({level:{percent:20},charging:true}),'critical')
  assert.equal(tone({level:{percent:75},charging:true}),'charge')
})
test('versioned themes round-trip and reject injected or unknown fields',()=>{
  assert.deepEqual(parseTheme(JSON.stringify(defaultTheme)),defaultTheme)
  for(const content of [
    {...defaultTheme,version:2},{...defaultTheme,background:'url(https://example.invalid)'},
    {...defaultTheme,font:'C:\\user\\file'},{...defaultTheme,script:'anything'},
  ]) assert.throws(()=>parseTheme(JSON.stringify(content)))
  assert.throws(()=>parseTheme(' '.repeat(8193)))
})
test('export escapes quotes and spreadsheet formulas, with UTC dates',()=>{
  const text=csv([{device:'my:1',name:'=5+"hey"',source:'xinput',session:1,at:0,until:10,kind:'tier',level:0,charging:false}])
  assert.match(text, /"'=5\+""hey"""/)
  assert.match(text,/1970-01-01T00:00:10.000Z/)
})
