import {mkdir,readFile,writeFile} from 'node:fs/promises'
import {dirname,join,resolve} from 'node:path'
import assert from 'node:assert/strict'
const endpoint='http://127.0.0.1:4444'
const binary=resolve('src-tauri/target/debug/volt')
const output=resolve('app-review-results/panel')
await mkdir(output,{recursive:true})
const profile=join(dirname(binary),'Volt-1.2-review')
await mkdir(profile,{recursive:true})
const settingsPath=join(profile,'settings.json')
const previous=await readFile(settingsPath,'utf8').then(JSON.parse,error=>{
 if(error.code==='ENOENT')return {}
 throw error
})
await writeFile(settingsPath,JSON.stringify({...previous,version:3,retention:90,check_updates:false,update_prompt_seen:true}))

const pause=ms=>new Promise(r=>setTimeout(r,ms))
async function call(method,path,body){
 const response=await fetch(endpoint+path,{method,headers:{'Content-Type':'application/json'},...(body?{body:JSON.stringify(body)}:{})})
 const json=await response.json()
 if(!response.ok||json.value?.error)throw Error(json.value?.message??response.statusText)
 return json.value
}
async function wait(fn,timeout=15000){
 let last
 for(const deadline=Date.now()+timeout;Date.now()<deadline;){
  try{const value=await fn();if(value)return value}catch(error){last=error}
  await pause(150)
 }
 throw last??Error('Expected WebKitGTK state did not appear')
}
await wait(()=>call('GET','/status'))
const session=await call('POST','/session',{capabilities:{alwaysMatch:{browserName:'wry','tauri:options':{application:binary,args:['--app-review']}}}})
const base='/session/'+session.sessionId
const execute=script=>call('POST',base+'/execute/sync',{script:'return ('+script+')',args:[]})
const click=(selector,index=0)=>execute(`(()=>{const el=document.querySelectorAll(${JSON.stringify(selector)})[${index}];if(!el)return false;el.click();return true})()`)
const h1=()=>execute('document.querySelector("h1")?.innerText')
const checks=[]
try{
 await wait(()=>execute('document.querySelector(".shell")?.dataset.view==="devices"'))
 await wait(()=>execute('document.querySelectorAll(".device-card").length>=4'))
 for(const [width,height] of [[1120,780],[640,600]]){
  await call('POST',base+'/window/rect',{x:0,y:0,width,height})
  for(const lang of ['es','en']){
   assert.equal(await click('nav button',3),true)
   await wait(()=>execute('!!document.querySelector("select.locale-select")'))
   await execute(`(()=>{const select=document.querySelector("select.locale-select");select.value=${JSON.stringify(lang)};select.dispatchEvent(new Event('change',{bubbles:true}));return true})()`)
   await wait(()=>execute('document.documentElement.lang === '+JSON.stringify(lang)))
   await wait(()=>execute('!!document.querySelector(".appearance-choices")'))
   for(const palette of ['emerald','blue','violet']){
    assert.equal(await click('.palettes button',['emerald','blue','violet'].indexOf(palette)),true)
    await wait(()=>execute('document.querySelector(".shell")?.dataset.palette==='+JSON.stringify(palette)))
   }
   for(const [theme,index] of [['light',1],['dark',2]]){
    await wait(()=>execute('document.querySelector(".shell")?.dataset.view==="settings" && !!document.querySelector(".segmented")'))
    assert.equal(await click('#setting-theme .segmented button',index),true)
    await wait(()=>execute('document.querySelector(".shell").dataset.theme === '+JSON.stringify(theme)))
    assert.equal(await click('#setting-material .segmented button',1),true)
    await wait(()=>execute('document.querySelector(".shell")?.dataset.surface==="glass"'))
    assert.equal(await click('#setting-material .segmented button',0),true)
    await wait(()=>execute('document.querySelector(".shell")?.dataset.surface==="solid"'))
    for(const [view,nav,labels] of [['settings',3,['Ajustes','Settings']],['devices',0,['Dispositivos','Devices']],['discover',1,['Añadir dispositivo','Add device']],['health',2,['Salud de batería','Battery health']]]){
     if(view!=='settings')assert.equal(await click('nav button',nav),true)
     await wait(async()=>await h1()===labels[lang==='en'?1:0])
     await pause(250)
     const state=await execute('(()=>{const el=document.querySelector(".workspace");return {width:el.clientWidth,scrollWidth:el.scrollWidth,title:document.querySelector("h1").innerText}})()')
     assert.ok(state.scrollWidth<=state.width+1,JSON.stringify(state))
     await writeFile(join(output,`${width}-${lang}-${theme}-${view}.png`),await call('GET',base+'/screenshot'),'base64')
     checks.push({width,height,lang,theme,view,title:state.title,overflow:false})
    }
    await click('nav button',3)
   }
  }
 }
 await click('nav button',3)
 await wait(()=>execute('document.querySelector(".shell")?.dataset.view==="settings"'))
 assert.equal(await click('.settings-tabs button',4),true)
 const checkSafety=() => {
   const storage=[...document.querySelectorAll('details.settings-details')].find(detail=>detail.querySelector('summary')?.textContent.includes('Data and storage'));
   if (!storage) return null;
   storage.open=true;
   const legacy=storage.innerText.includes('Your existing limit is still active') &&
     storage.innerText.includes('Keep indefinitely');
   const retention=Number(storage.querySelector('input[type=number]')?.value);
   [...storage.querySelectorAll('button')].find(button=>button.textContent.includes('Open history')).click();
   return {legacy,retention};
 }
 const safety=await wait(()=>execute('('+checkSafety.toString()+')()'))
 assert.deepEqual(safety,{legacy:true,retention:90})
 const periods=await wait(()=>execute('(()=>{const values=[...document.querySelectorAll(".field-grid select")].at(-1)?.options;return values?.length===7 ? [...values].map(option=>Number(option.value)) : null})()'))
 assert.deepEqual(periods,[7,30,90,180,365,730,0])
 await writeFile(join(output,'history-safety.json'),JSON.stringify({safety,periods},null,2))
}finally{
 await writeFile(join(output,'checks.json'),JSON.stringify(checks,null,2))
 await call('DELETE',base).catch(()=>{})
}
