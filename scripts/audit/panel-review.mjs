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
await writeFile(settingsPath,JSON.stringify({...previous,version:3,retention:90,check_updates:false,update_prompt_seen:true,navigation:'dock',rail_expanded:false}))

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
const inPanel=fn=>execute('('+fn.toString()+')()')

function measureCards(){
 const active=document.querySelector('.device-card:not(.device-offline)')
 const offline=document.querySelector('.offline-group .device-offline')
 if(!active || !offline || !active.offsetWidth || !offline.offsetWidth) return null
 const a=active.getBoundingClientRect(), b=offline.getBoundingClientRect()
 return {
  active:a.width, offline:b.width, offset:Math.abs(a.left-b.left),
  grid:offline.parentElement.clientWidth, overflow:offline.scrollWidth-offline.clientWidth,
  name:offline.querySelector('.device-identity strong').textContent.trim(),
  open:offline.open, picker:offline.querySelector('.icon-trigger').getAttribute('aria-expanded'),
  view:document.querySelector('.shell').dataset.view
 }
}

async function checkOfflineCard(wide){
 assert.equal(await click('.device-option-group:last-child .segmented button',0),true)
 await wait(()=>execute('!!document.querySelector(".offline-group .device-grid:not(.dense-grid)")'))
 const card=await wait(()=>inPanel(measureCards))
 assert.ok(card.name && !card.open && card.overflow<=1,JSON.stringify(card))
 if(wide){
  assert.ok(card.offset<=2 && Math.abs(card.active-card.offline)<=2,JSON.stringify(card))
  assert.ok(card.offline<card.grid/2,JSON.stringify(card))
 }
 for(const open of [true,false]){
  assert.equal(await click('.device-offline > summary'),true)
  const state=await inPanel(measureCards)
  assert.equal(state.open,open)
  assert.equal(state.name,card.name)
  assert.equal(state.view,'devices')
  assert.equal(state.picker,'false')
  assert.ok(state.overflow<=1,JSON.stringify(state))
 }
}

function menuFits(){
 const trigger=document.querySelector('.appearance-shortcut')
 const menu=document.querySelector('.appearance-popover')
 if(!trigger || !menu || !menu.offsetWidth) return false
 const box=menu.getBoundingClientRect()
 return box.top>=0 && box.left>=0 && box.right<=innerWidth && box.bottom<=innerHeight &&
  box.bottom<=trigger.getBoundingClientRect().top+1 &&
  menu.scrollWidth<=menu.clientWidth+1 && menu.scrollHeight<=menu.clientHeight+1
}

const navChoice=kind=>`#setting-navigation .navigation-choice[data-kind="${kind}"]`
const choicePressed=kind=>`document.querySelector(${JSON.stringify(navChoice(kind))})?.getAttribute("aria-pressed")`
function railLayout(){
 const shell=document.querySelector('.shell')
 const sidebar=document.querySelector('.sidebar')
 const nav=document.querySelector('.sidebar .navigation')
 if(!shell || !sidebar || !nav || !nav.offsetWidth) return null
 const box=sidebar.getBoundingClientRect()
 const buttons=[...document.querySelectorAll('.sidebar .navigation > button')]
 const expand=document.querySelector('.rail-expand')
 return {
  viewport:innerWidth,
  navigation:shell.dataset.navigation,
  expanded:shell.dataset.railExpanded,
  sidebarWidth:box.width, sidebarLeft:box.left, sidebarRight:box.right,
  navDirection:getComputedStyle(nav).flexDirection,
  sidebarOverflow:sidebar.scrollWidth-sidebar.clientWidth,
  navOverflow:nav.scrollWidth-nav.clientWidth,
  documentOverflow:document.documentElement.scrollWidth-innerWidth,
  expandHidden:!expand || getComputedStyle(expand).display==='none' || expand.getClientRects().length===0,
  buttons:buttons.map(button=>{
   const rect=button.getBoundingClientRect()
   const label=button.querySelector('.nav-label')
   const labelBox=label?.getBoundingClientRect()
   return {
    left:rect.left, right:rect.right, top:rect.top, bottom:rect.bottom, width:rect.width, height:rect.height,
    contained:rect.left>=box.left-1 && rect.right<=box.right+1 && rect.top>=box.top-1 && rect.bottom<=box.bottom+1,
    inViewport:rect.left>=0 && rect.right<=innerWidth+1 && rect.top>=0 && rect.bottom<=innerHeight+1,
    labelVisible:!!labelBox && labelBox.width>0 && labelBox.height>0 && labelBox.left>=0 && labelBox.right<=innerWidth+1 && label.scrollWidth<=label.clientWidth+1
   }
  })
 }
}

const checks=[]
try{
 await wait(()=>execute('document.querySelector(".shell")?.dataset.view==="devices"'))
 await wait(()=>execute('document.querySelectorAll(".device-card").length>=4'))
 for(const [width,height] of [[1120,780],[640,600]]){
  await call('POST',base+'/window/rect',{x:0,y:0,width,height})
  for(const lang of ['es','en']){
   assert.equal(await click('.sidebar nav > button',3),true)
   await wait(()=>execute('!!document.querySelector("select.locale-select")'))
   await execute(`(()=>{const select=document.querySelector("select.locale-select");select.value=${JSON.stringify(lang)};select.dispatchEvent(new Event('change',{bubbles:true}));return true})()`)
   await wait(()=>execute('document.documentElement.lang === '+JSON.stringify(lang)))
   await wait(()=>execute('!!document.querySelector(".appearance-choices")'))
   const paletteDom=['titanium','blue','violet']
   for(const palette of ['blue','violet','titanium']){
    assert.equal(await click('.palettes button',paletteDom.indexOf(palette)),true)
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
     if(view!=='settings')assert.equal(await click('.sidebar nav > button',nav),true)
     await wait(async()=>await h1()===labels[lang==='en'?1:0])
     await pause(250)
     if(view==='devices') await checkOfflineCard(width===1120)
     const state=await execute('(()=>{const el=document.querySelector(".workspace");return {width:el.clientWidth,scrollWidth:el.scrollWidth,title:document.querySelector("h1").innerText}})()')
     assert.ok(state.scrollWidth<=state.width+1,JSON.stringify(state))
     assert.equal(await execute('document.querySelector(".shell")?.dataset.palette'),'titanium')
     await writeFile(join(output,`${width}-${lang}-${theme}-${view}.png`),await call('GET',base+'/screenshot'),'base64')
     checks.push({width,height,lang,theme,view,title:state.title,palette:'titanium',overflow:false})
    }
    await click('.sidebar nav > button',3)
   }
  }
 }
 // Wide-window quick appearance access regression
 await call('POST',base+'/window/rect',{x:0,y:0,width:1120,height:780})
 assert.equal(await click('.sidebar nav > button',0),true)
 await wait(()=>execute('document.querySelector(".shell")?.dataset.view==="devices"'))
 assert.equal(await click('.appearance-shortcut',0),true)
 await wait(()=>execute('document.querySelector(".appearance-shortcut")?.getAttribute("aria-expanded")==="true"'))
 await wait(()=>inPanel(menuFits))
 assert.equal(await click('.appearance-popover .surface-modes button',1),true)
 await wait(()=>execute('document.querySelector(".shell")?.dataset.surface==="glass"'))
 await wait(()=>execute('!!document.querySelector(".appearance-popover input[type=range]")'))
 await wait(()=>inPanel(menuFits))
 assert.equal(await execute('document.querySelector(".shell")?.dataset.view'),'devices')
 assert.equal(await click('.appearance-popover .surface-modes button',0),true)
 await wait(()=>execute('document.querySelector(".shell")?.dataset.surface==="solid"'))
 await execute('document.dispatchEvent(new KeyboardEvent("keydown",{key:"Escape",bubbles:true}))')
 await wait(()=>execute('!document.querySelector(".appearance-popover")'))
 assert.equal(await execute('document.querySelector(".appearance-shortcut")?.getAttribute("aria-expanded")'),'false')
 assert.equal(await execute('document.activeElement===document.querySelector(".appearance-shortcut")'),true)
 await click('.sidebar nav > button',3)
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
 // Rail navigation regression, independent from the matrix above.
 await call('POST',base+'/window/rect',{x:0,y:0,width:1120,height:780})
 await wait(()=>execute('innerWidth>=1000'))
 assert.equal(await click('.sidebar nav > button',3),true)
 await wait(()=>execute('document.querySelector(".shell")?.dataset.view==="settings"'))
 await wait(()=>execute(`!!document.querySelector(${JSON.stringify(navChoice('dock'))})`))
 assert.equal(await click('.settings-tabs button',0),true)
 await wait(()=>execute('document.querySelector(".shell")?.dataset.navigation==="dock"'))
 assert.equal(await execute(choicePressed('dock')),'true')
 assert.equal(await execute(choicePressed('rail')),'false')
 assert.equal(await click(navChoice('rail')),true)
 let collapsed=await wait(async()=>{const state=await inPanel(railLayout);return state && state.navigation==='rail'?state:null})
 if(collapsed.expanded==='true'){
  assert.equal(await click('.rail-expand'),true)
  collapsed=await wait(async()=>{const state=await inPanel(railLayout);return state && state.navigation==='rail' && state.expanded==='false'?state:null})
 }
 assert.equal(collapsed.expanded,'false')
 assert.equal(await execute(`${choicePressed('rail')}==="true" && ${choicePressed('dock')}==="false"`),true)
 assert.equal(await click('.rail-expand'),true)
 const expanded=await wait(async()=>{const state=await inPanel(railLayout);return state && state.navigation==='rail' && state.expanded==='true'?state:null})
 assert.ok(expanded.sidebarWidth>collapsed.sidebarWidth+20,JSON.stringify({collapsed:collapsed.sidebarWidth,expanded:expanded.sidebarWidth}))
 await call('POST',base+'/window/rect',{x:0,y:0,width:480,height:600})
 const compact=await wait(async()=>{const state=await inPanel(railLayout);return state && state.viewport<=630?state:null})
 assert.equal(compact.navigation,'rail')
 assert.equal(compact.navDirection,'row')
 assert.equal(compact.expandHidden,true)
 assert.equal(compact.buttons.length,4)
 for(const button of compact.buttons) assert.ok(button.width>0 && button.height>0 && button.contained && button.inViewport && button.labelVisible,JSON.stringify(compact))
 assert.ok(compact.sidebarOverflow<=1 && compact.navOverflow<=1 && compact.documentOverflow<=1,JSON.stringify(compact))
 await call('POST',base+'/window/rect',{x:0,y:0,width:1120,height:780})
 const restored=await wait(async()=>{const state=await inPanel(railLayout);return state && state.viewport>630 && state.navigation==='rail' && state.expanded==='true' && state.sidebarWidth>collapsed.sidebarWidth+20?state:null})
 assert.equal(restored.navDirection,'column')
 assert.equal(await click('.rail-expand'),true)
 const recollapsed=await wait(async()=>{const state=await inPanel(railLayout);return state && state.navigation==='rail' && state.expanded==='false'?state:null})
 assert.ok(recollapsed.sidebarWidth<restored.sidebarWidth-20,JSON.stringify({restored:restored.sidebarWidth,collapsed:recollapsed.sidebarWidth}))
 assert.equal(await click('.sidebar nav > button',3),true)
 await wait(()=>execute('document.querySelector(".shell")?.dataset.view==="settings"'))
 await wait(()=>execute(`!!document.querySelector(${JSON.stringify(navChoice('dock'))})`))
 assert.equal(await click(navChoice('dock')),true)
 await wait(()=>execute('document.querySelector(".shell")?.dataset.navigation==="dock"'))
 assert.equal(await execute(`${choicePressed('dock')}==="true" && ${choicePressed('rail')}==="false"`),true)
}finally{
 await writeFile(join(output,'checks.json'),JSON.stringify(checks,null,2))
 await call('DELETE',base).catch(()=>{})
}
