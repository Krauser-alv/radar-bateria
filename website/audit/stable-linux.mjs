import assert from 'node:assert/strict'
import { mkdir, writeFile } from 'node:fs/promises'
import { dirname, join, resolve } from 'node:path'
import { DatabaseSync } from 'node:sqlite'

const [application, output, command] = process.argv.slice(2)
const directory = resolve(output)
const data = join(dirname(resolve(application)),'Volt-data')
const language = process.env.RADAR_CAPTURE_LANGUAGE || 'es'
assert.ok(['es','en'].includes(language))
const labelFor = (es,en) => language === 'en' ? en : es
const fixtures = [
  ['gaming_input_Xbox',labelFor('Mando Xbox','Xbox controller'),'controller'],
  ['headset_G733',labelFor('Audífonos inalámbricos','Wireless headset'),'headset'],
  ['mouse_Radar',labelFor('Ratón inalámbrico','Wireless mouse'),'mouse'],
  ['keyboard_Radar',labelFor('Teclado inalámbrico','Wireless keyboard'),'keyboard'],
].map(([path, name, category])=>['upower:/org/freedesktop/UPower/devices/'+path,name,category])
const pause = ms => new Promise(r=>setTimeout(r,ms))
if (command==='prepare') {
  await mkdir(directory,{recursive:true})
  await mkdir(data)
  await writeFile(join(data,'settings.json'),JSON.stringify({
    version:4, language, update_prompt_seen:true, tracked:fixtures.map(([id])=>id), bluetooth:true, enabled:false, history:true, startup:false,
    shortcut_enabled:false, migrated:true, reduce_motion:true,
  }))
  const db=new DatabaseSync(join(data,'history.sqlite3'))
  db.exec(`
    CREATE TABLE device_catalog(id TEXT PRIMARY KEY,name TEXT NOT NULL,category TEXT NOT NULL);
    CREATE TABLE readings(id INTEGER PRIMARY KEY,device TEXT NOT NULL,name TEXT NOT NULL,source TEXT NOT NULL,
      session INTEGER NOT NULL,at INTEGER NOT NULL,until INTEGER NOT NULL,kind TEXT NOT NULL,level INTEGER NOT NULL,charging INTEGER NOT NULL);
  `)
  const device=db.prepare('INSERT INTO device_catalog VALUES(?,?,?)')
  const reading=db.prepare("INSERT INTO readings(device,name,source,session,at,until,kind,level,charging) VALUES (?,?,'upower',?,?,?,'percent',?,0)")
  const now=Math.floor(Date.now()/1000)
  for(const [index,[id,name,category]] of fixtures.entries()){
    device.run(id,name,category)
    for(let cycle=0;cycle<10;cycle++){
      const baseStep=[750,1100,1850,2500][index]
      const step=cycle<5?baseStep:Math.round(baseStep*[.92,.84,1.02,.97][index])
      const start=now-(10-cycle)*86400-3600
      for(const [offset,level] of [85,81,76,70,65,59,53].entries()){
        const at=start+offset*step
        reading.run(id,name,cycle+1,at,at+step-30,level)
      }
    }
  }
  db.close()
  process.exit(0)
}
async function retry(fn, message) {
  let error
  for(let i=0;i<100;i++){
    try { const value=await fn(); if(value)return value } catch(e){error=e}
    await pause(200)
  }
  throw Error(message,{cause:error})
}
async function webdriver(method, path, body) {
  const response=await fetch('http://127.0.0.1:4444'+path,{
    method, ...(body===undefined?{}:{headers:{'Content-Type':'application/json'},body:JSON.stringify(body)}),
    signal:AbortSignal.timeout(15000),
  })
  const {value}=await response.json()
  if(!response.ok) throw Error(JSON.stringify(value))
  return value
}
await retry(()=>webdriver('GET','/status'),'Falta tauri-driver')
const session=await webdriver('POST','/session',{capabilities:{alwaysMatch:{
  browserName:'wry','tauri:options':{application:resolve(application),args:['--portable']},
}}})
const base='/session/'+session.sessionId
const run=script=>webdriver('POST',base+'/execute/sync',{script:'return ('+script+')',args:[]})
const click=async(selector,text)=>run(`(()=>{const element=[...document.querySelectorAll(${JSON.stringify(selector)})].find(e=>e.textContent.trim()===${JSON.stringify(text)});if(!element)return false;element.click();return true})()`)
const wait=condition=>retry(()=>run(condition),condition)
const nav=async(label,view)=>{
  assert.equal(await click('nav button',label),true)
  await wait(`document.querySelector('.shell').dataset.view===${JSON.stringify(view)}`)
}
const save=async(name)=>{
  await pause(450)
  await wait('!document.querySelector(".battery-toast, .update-consent")')
  await writeFile(join(directory,name+'.png'),Buffer.from(await webdriver('GET',base+'/screenshot'),'base64'))
}
try {
  await wait('Boolean(document.querySelector(".shell"))')
  await webdriver('POST',base+'/window/rect',{x:0,y:0,width:1366,height:768})
  for(const [theme,label] of [['dark',labelFor('Oscuro','Dark')],['light',labelFor('Claro','Light')]]){
    await nav(labelFor('Ajustes','Settings'),'settings')
    await wait('Boolean(document.querySelector(".settings-layout"))')
    assert.equal(await click('button',label),true)
    await wait(`document.querySelector('.shell').dataset.theme===${JSON.stringify(theme)}`)
    await save('settings-'+theme)
    await nav(labelFor('Dispositivos','Devices'),'devices')
    await wait('document.querySelectorAll(".device-card").length===4')
    assert.equal(await run('document.title.includes("pruebas")'),false)
    await save('devices-'+theme)
    await nav(labelFor('Salud de batería','Battery health'),'health')
    await wait('Boolean(document.querySelector("#health-internal")) && document.querySelectorAll(".health-card").length===6')
    assert.equal(await run(`[...document.querySelectorAll("button")].some(b=>b.textContent.trim()===${JSON.stringify(labelFor('Ejemplos simulados','Simulated examples'))})`),false)
    await save('health-'+theme)
    await nav(labelFor('Ajustes','Settings'),'settings')
    await wait('Boolean(document.querySelector(".settings-details summary"))')
    assert.equal(await click('.settings-details summary',labelFor('Datos y almacenamiento','Data and storage')),true)
    assert.equal(await click('button',labelFor('Abrir historial','Open history')),true)
    await wait('document.querySelector(".shell").dataset.view==="history" && Boolean(document.querySelector(".workspace select")?.options.length>1)')
    await run(`(()=>{const list=document.querySelector('.workspace select');const option=[...list.options].find(o=>o.textContent.includes(${JSON.stringify(fixtures[1][1])}));if(option){list.value=option.value;list.dispatchEvent(new Event('change',{bubbles:true}))}})()`)
    await wait('Boolean(document.querySelector(".workspace .chart"))').catch(()=>{})
    await save('history-'+theme)
  }
  console.log('Capturas reales de la edición publicada · WebKitGTK')
} finally {
  await webdriver('DELETE',base)
}
