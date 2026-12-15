import assert from 'node:assert/strict'
import test from 'node:test'
import {clone,defaults} from '../src/model.js'
import {mergePreferenceEdits} from '../src/preferences.js'

test('merges distinct properties of a device created concurrently',()=>{
  const base={devices:{}}
  const draft={devices:{pad:{alias:'Nuevo'}}}
  const latest={devices:{pad:{icon:'mouse'}}}

  assert.deepEqual(mergePreferenceEdits(base,draft,latest),{
    devices:{pad:{alias:'Nuevo',icon:'mouse'}},
  })
})

test('merges concurrent nested additions when their parent was absent',()=>{
  const draft={devices:{pad:{display:{label:'Mando'}}}}
  const latest={devices:{pad:{display:{color:'lavanda'},icon:'mouse'}}}
  assert.deepEqual(mergePreferenceEdits({},draft,latest),{
    devices:{pad:{display:{label:'Mando',color:'lavanda'},icon:'mouse'}},
  })
})

test('retry keeps draft inputs and concurrent native changes in the same profile',()=>{
  const accepted=defaults()
  const draft=clone(accepted)
  const current=clone(accepted)
  draft.profiles[0].theme.mode='dark'
  draft.poll_secs=45
  current.enabled=false
  current.profiles[0].positions.group={monitor:'2',x:{near:16},y:{far:16}}

  const merged=mergePreferenceEdits(accepted,draft,current)
  assert.equal(merged.profiles[0].theme.mode,'dark')
  assert.equal(merged.poll_secs,45)
  assert.equal(merged.enabled,false)
  assert.deepEqual(merged.profiles[0].positions,current.profiles[0].positions)
})

test('retry preserves intentional deletions and applies local edits made after the rejection',()=>{
  const accepted=defaults()
  accepted.devices.pad={alias:'Mando',icon:'controller'}
  const draft=clone(accepted)
  const current=clone(accepted)
  delete draft.devices.pad.icon
  draft.devices.pad.alias='Mando principal'
  current.devices.pad.alias='Mando de sala'
  current.devices.pad.stale_days=7
  current.devices.mouse={alias:'Ratón'}

  assert.deepEqual(mergePreferenceEdits(accepted,draft,current).devices,{
    pad:{alias:'Mando principal',stale_days:7},mouse:{alias:'Ratón'},
  })
})
