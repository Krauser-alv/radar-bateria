import {mkdir,writeFile} from 'node:fs/promises'
import {join,resolve} from 'node:path'
import assert from 'node:assert/strict'
const endpoint='http://127.0.0.1:4444'
const binary=resolve('src-tauri/target/debug/volt')
const output=resolve('app-review-results/panel')
await mkdir(output,{recursive:true})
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
   for(const [theme,index] of [['light',1],['dark',2]]){
    await wait(()=>execute('document.querySelector(".shell")?.dataset.view==="settings" && !!document.querySelector(".segmented")'))
    assert.equal(await click('.segmented button',index),true)
    await wait(()=>execute('document.querySelector(".shell").dataset.theme === '+JSON.stringify(theme)))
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
}finally{
 await writeFile(join(output,'checks.json'),JSON.stringify(checks,null,2))
 await call('DELETE',base).catch(()=>{})
}
