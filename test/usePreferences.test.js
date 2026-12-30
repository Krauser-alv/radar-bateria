import assert from 'node:assert/strict'
import test from 'node:test'
import {effectScope,ref} from 'vue'
import {clone,defaults} from '../src/model.js'
import {usePreferences} from '../src/usePreferences.js'

function deferred(){
  let resolve,reject
  const promise=new Promise((accept,deny)=>{resolve=accept;reject=deny})
  return {promise,resolve,reject}
}

function settle(){
  return new Promise(resolve=>setImmediate(resolve))
}

function setup(initial=defaults()){
  const settings=ref(clone(initial))
  const ready=ref(true)
  const calls=[]
  const assigned=[]
  const afterSaves=[]
  const invoke=(command,args)=>{
    const pending=deferred()
    calls.push({
      command,
      args:args===undefined?undefined:clone(args),
      resolve:pending.resolve,
      reject:pending.reject,
    })
    return pending.promise
  }
  const scope=effectScope()
  const api=scope.run(()=>usePreferences({
    settings,ready,native:true,invoke,
    onAssigned:value=>assigned.push(clone(value)),
    afterSave:()=>afterSaves.push(true),
  }))
  return {settings,ready,calls,assigned,afterSaves,api,scope}
}

test('last navigation edit persists while a save is in flight and stale snapshots are ignored',async t=>{
  const initial=defaults()
  const h=setup(initial)
  t.after(()=>h.scope.stop())
  h.api.acceptSnapshot({revision:7,settings:clone(initial)})

  h.settings.value.navigation='rail'
  const saveFirst=h.api.save()
  assert.equal(h.calls.length,1)
  assert.equal(h.calls[0].command,'preferences')
  assert.deepEqual(h.calls[0].args,{
    settings:{...clone(initial),navigation:'rail'},
    revision:7,
  })

  h.settings.value.rail_expanded=true
  h.settings.value.poll_secs=45
  h.api.acceptSnapshot({revision:6,settings:clone(initial)})
  h.settings.value.navigation='dock'
  const flush=h.api.save()
  assert.equal(flush,saveFirst)
  assert.equal(h.calls.length,1)

  h.calls[0].resolve(8)
  await settle()
  assert.equal(h.calls.length,2)
  assert.equal(h.calls[1].command,'preferences')
  assert.equal(h.calls[1].args.revision,8)
  assert.equal(h.calls[1].args.settings.navigation,'dock')
  assert.equal(h.calls[1].args.settings.rail_expanded,true)
  assert.equal(h.calls[1].args.settings.poll_secs,45)

  h.api.acceptSnapshot({
    revision:8,
    settings:{...clone(initial),navigation:'rail',rail_expanded:false},
  })
  h.calls[1].resolve(9)
  assert.equal(await saveFirst,true)
  assert.equal(await flush,true)
  await settle()

  assert.equal(h.settings.value.navigation,'dock')
  assert.equal(h.settings.value.rail_expanded,true)
  assert.equal(h.settings.value.poll_secs,45)
  assert.equal(h.api.saveIssue.value,'')
  assert.equal(h.calls.length,2)
  assert.equal(h.afterSaves.length,1)
  h.api.acceptSnapshot({
    revision:8,
    settings:{...clone(initial),navigation:'rail',rail_expanded:false},
  })
  await settle()
  assert.equal(h.settings.value.navigation,'dock')
  assert.equal(h.settings.value.rail_expanded,true)
  assert.equal(await h.api.save(),true)
  assert.equal(h.calls.length,2)
})

test('flush during debounce writes once and waits for the latest pending edit',async t=>{
  const initial=defaults()
  const h=setup(initial)
  t.after(()=>h.scope.stop())
  h.api.acceptSnapshot({revision:3,settings:clone(initial)})

  h.settings.value.navigation='rail'
  h.settings.value.rail_expanded=true
  assert.equal(h.calls.length,0)
  const debounceFlush=h.api.save()
  const repeated=h.api.save()
  assert.equal(debounceFlush,repeated)
  assert.equal(h.calls.length,1)
  assert.equal(h.calls[0].args.settings.navigation,'rail')
  assert.equal(h.calls[0].args.settings.rail_expanded,true)
  h.calls[0].resolve(4)
  assert.equal(await debounceFlush,true)
  assert.equal(await repeated,true)
  await settle()
  assert.equal(h.calls.length,1)
  assert.equal(h.afterSaves.length,1)

  h.settings.value.navigation='dock'
  const pending=h.api.save()
  assert.equal(h.calls.length,2)
  h.settings.value.rail_expanded=false
  h.settings.value.poll_secs=45
  const flush=h.api.save()
  const flushAgain=h.api.save()
  assert.equal(flush,pending)
  assert.equal(flushAgain,pending)
  assert.equal(h.calls.length,2)
  h.calls[1].resolve(5)
  await settle()
  assert.equal(h.calls.length,3)
  assert.equal(h.calls[2].args.revision,5)
  assert.equal(h.calls[2].args.settings.navigation,'dock')
  assert.equal(h.calls[2].args.settings.rail_expanded,false)
  assert.equal(h.calls[2].args.settings.poll_secs,45)
  h.calls[2].resolve(6)
  assert.equal(await pending,true)
  assert.equal(await flush,true)
  assert.equal(await flushAgain,true)
  await settle()
  assert.equal(h.calls.length,3)
  assert.equal(h.afterSaves.length,2)
  assert.equal(h.settings.value.navigation,'dock')
  assert.equal(h.settings.value.rail_expanded,false)
  assert.equal(h.settings.value.poll_secs,45)
  assert.equal(await h.api.save(),true)
  assert.equal(h.calls.length,3)
  assert.equal(h.afterSaves.length,2)
})

test('stale revision rejection retries from a newer snapshot without resurrecting old values',async t=>{
  const initial=defaults()
  const h=setup(initial)
  t.after(()=>h.scope.stop())
  h.api.acceptSnapshot({revision:10,settings:clone(initial)})

  h.settings.value.navigation='rail'
  const failed=h.api.save()
  assert.equal(h.calls.length,1)
  assert.equal(h.calls[0].command,'preferences')
  assert.equal(h.calls[0].args.revision,10)
  h.calls[0].reject(new Error('stale revision'))
  assert.equal(await failed,false)
  await settle()
  assert.equal(h.api.saveIssue.value,'stale revision')
  assert.equal(h.settings.value.navigation,'rail')

  const retry=h.api.save()
  assert.equal(h.calls.length,2)
  assert.equal(h.calls[1].command,'snapshot')
  h.settings.value.rail_expanded=true
  h.settings.value.appearance.palette='blue'
  h.settings.value.devices.mouse={alias:'Ratón local'}
  const flush=h.api.save()
  assert.equal(flush,retry)
  assert.equal(h.calls.length,2)

  const latest=clone(initial)
  latest.appearance.icon='hex'
  latest.appearance.surface='glass'
  latest.devices={pad:{alias:'Mando ajeno'}}
  latest.enabled=false
  latest.poll_secs=45
  latest.language='en'
  h.calls[1].resolve({revision:12,settings:latest})
  await settle()
  assert.equal(h.calls.length,3)
  assert.equal(h.calls[2].command,'preferences')
  assert.equal(h.calls[2].args.revision,12)
  const draft=h.calls[2].args.settings
  assert.equal(draft.navigation,'rail')
  assert.equal(draft.rail_expanded,true)
  assert.equal(draft.appearance.palette,'blue')
  assert.equal(draft.appearance.icon,'hex')
  assert.equal(draft.appearance.surface,'glass')
  assert.deepEqual(draft.devices,{
    mouse:{alias:'Ratón local'},
    pad:{alias:'Mando ajeno'},
  })
  assert.equal(draft.enabled,false)
  assert.equal(draft.poll_secs,45)
  assert.equal(draft.language,'en')
  assert.equal(h.assigned.length,1)
  assert.deepEqual(h.assigned[0],draft)

  h.calls[2].resolve(13)
  assert.equal(await retry,true)
  assert.equal(await flush,true)
  await settle()
  assert.equal(h.api.saveIssue.value,'')
  assert.deepEqual(h.settings.value,draft)
  assert.equal(h.calls.length,3)
  assert.equal(h.afterSaves.length,2)
  assert.equal(await h.api.save(),true)
  assert.equal(h.calls.length,3)
})

test('new revision after restore refreshes rail and expansion without writing',async t=>{
  const initial=defaults()
  const h=setup(initial)
  t.after(()=>h.scope.stop())
  h.api.acceptSnapshot({revision:4,settings:clone(initial)})
  assert.equal(h.assigned.length,0)

  const restored={...clone(initial),navigation:'rail',rail_expanded:true,poll_secs:45}
  h.api.acceptSnapshot({revision:5,settings:restored})
  await settle()
  assert.equal(h.settings.value.navigation,'rail')
  assert.equal(h.settings.value.rail_expanded,true)
  assert.equal(h.settings.value.poll_secs,45)
  assert.equal(h.assigned.length,1)
  assert.deepEqual(h.assigned[0],restored)
  assert.equal(h.calls.length,0)
  assert.equal(h.afterSaves.length,0)

  h.api.acceptSnapshot({
    revision:5,
    settings:{...clone(initial),navigation:'dock',rail_expanded:false},
  })
  h.api.acceptSnapshot({revision:4,settings:clone(initial)})
  await settle()
  assert.equal(h.settings.value.navigation,'rail')
  assert.equal(h.settings.value.rail_expanded,true)
  assert.equal(h.assigned.length,1)
  assert.equal(h.calls.length,0)
  assert.equal(h.afterSaves.length,0)
  assert.equal(await h.api.save(),true)
  assert.equal(h.calls.length,0)
})
