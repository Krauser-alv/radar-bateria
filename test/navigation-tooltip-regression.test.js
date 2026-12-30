import test, {afterEach} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {compileScript,parse} from '@vue/compiler-sfc'
import {createRenderer,h,nextTick,shallowRef} from 'vue'
import {setLanguage,t} from '../src/i18n.js'

const filename=new URL('../src/NavigationBar.vue',import.meta.url)
const {descriptor,errors}=parse(readFileSync(filename,'utf8'))
assert.deepEqual(errors,[])
const compiled=compileScript(descriptor,{id:'navigation-tooltip-test',inlineTemplate:true}).content
const stub='data:text/javascript,export default {render(){return null}}'
const source=compiled.replace(/^import ['"]\.\/navigation\.css['"]\r?\n/m,'')
  .replace(/(from )(['"])([^'"]+)\2/g,(_,from,quote,path)=>{
    const resolved=path.endsWith('.vue') ? stub
      : path.startsWith('.') ? new URL(path,filename).href : import.meta.resolve(path)
    return from+JSON.stringify(resolved)
  })
const {default:NavigationBar}=await import('data:text/javascript;base64,'+Buffer.from(source).toString('base64'))

const mounted=[]
afterEach(()=>{
  for(const app of mounted.splice(0)) app.unmount()
  setLanguage('es','es')
})

function node(type,text=''){
  return {
    type,text,props:{},children:[],parent:null,positionOffset:0,layoutReads:0,
    get isConnected(){return this.type==='root' || Boolean(this.parent?.isConnected)},
    getAttribute(key){return this.props[key] ?? null},
    getBoundingClientRect(){
      this.layoutReads++
      const top=(this.parent?.children.indexOf(this) ?? 0)*30+this.positionOffset
      return {top,right:64,height:30}
    },
  }
}
function remove(child){
  if(!child.parent) return
  child.parent.children.splice(child.parent.children.indexOf(child),1)
  child.parent=null
}
const renderer=createRenderer({
  createElement:node,createText:text=>node('#text',text),createComment:text=>node('#comment',text),
  setText(el,text){el.text=text},
  setElementText(el,text){
    for(const child of [...el.children]) remove(child)
    el.text=text
  },
  parentNode:el=>el.parent,
  nextSibling:el=>el.parent?.children[el.parent.children.indexOf(el)+1] ?? null,
  patchProp(el,key,previous,value){el.props[key]=value},
  insert(child,parent,anchor=null){
    remove(child)
    parent.children.splice(anchor ? parent.children.indexOf(anchor) : parent.children.length,0,child)
    child.parent=parent
  },
  remove,
})
function find(el,predicate){
  if(predicate(el)) return el
  for(const child of el.children){
    const match=find(child,predicate)
    if(match) return match
  }
}
const discoverIcon={render:()=>null}
function mount(overrides={}){
  const props=shallowRef({navigation:'rail',active:'devices',pending:2,
    devices:[],name:device=>device.alias || device.name,...overrides})
  const root=node('root')
  const app=renderer.createApp({
    render:()=>h(NavigationBar,{items:[['discover',t('ui.anadir_dispositivo'),discoverIcon]],...props.value}),
  })
  app.mount(root)
  mounted.push(app)
  return {
    async set(next){props.value={...props.value,...next};await nextTick()},
    option:label=>find(root,el=>el.type==='button' && el.props['data-tooltip']===label),
    tooltip:()=>find(root,el=>el.props.role==='tooltip')?.text,
  }
}

function device(id,overrides={}){
  return {id,name:'Auriculares',category:'headset',source:'ble',level:{percent:80},...overrides}
}
async function interact(button,event='onFocus'){
  assert.ok(button)
  button.props[event]({currentTarget:button})
  await nextTick()
}

test('open device tooltip follows replacement snapshots and closes when the anchor disappears',async()=>{
  const view=mount({devices:[device('demo:headset',{alias:'Primero'})]})
  const button=view.option('Primero · 80 %')
  await interact(button)
  assert.equal(view.tooltip(),'Primero · 80 %')

  await view.set({devices:[device('demo:headset',{alias:'Segundo',level:{percent:35}})]})
  assert.equal(view.option('Segundo · 35 %'),button)
  assert.equal(view.tooltip(),'Segundo · 35 %')

  await view.set({devices:[device('demo:headset',{alias:'Segundo',level:{percent:35},offline:true})]})
  assert.equal(view.tooltip(),'Segundo · Desconectado')
  setLanguage('en','en')
  await nextTick()
  assert.equal(view.tooltip(),'Segundo · Disconnected')

  await view.set({devices:[]})
  assert.equal(button.isConnected,false)
  assert.equal(view.tooltip(),undefined)
})

test('rail tooltip closes instead of following a moved anchor',async()=>{
  const other=device('demo:other',{alias:'Otro'})
  const headset=device('demo:headset',{alias:'Mío'})
  const view=mount({devices:[headset,other]})
  const button=view.option('Mío · 80 %')
  await interact(button,'onMouseenter')
  assert.equal(view.tooltip(),'Mío · 80 %')
  await view.set({devices:[{...other},{...headset}]})
  assert.equal(view.option('Mío · 80 %'),button)
  assert.equal(view.tooltip(),undefined)

  await interact(button)
  button.positionOffset=20
  await view.set({devices:[{...other},{...headset}]})
  assert.equal(view.tooltip(),undefined)
})

test('navigation tooltip uses the current count and language and stays inactive in dock',async()=>{
  const view=mount()
  const discover=view.option('Añadir dispositivo · 2 dispositivos por añadir')
  await interact(discover)
  assert.equal(view.tooltip(),'Añadir dispositivo · 2 dispositivos por añadir')
  await view.set({pending:1})
  assert.equal(view.tooltip(),'Añadir dispositivo · 1 dispositivo por añadir')

  setLanguage('en','en')
  await nextTick()
  assert.equal(view.tooltip(),'Add device · 1 device to add')
  await view.set({pending:0})
  assert.equal(view.tooltip(),'Add device')
  await interact(discover,'onBlur')
  const reads=discover.layoutReads
  await view.set({pending:3})
  assert.equal(view.tooltip(),undefined)
  assert.equal(discover.layoutReads,reads)

  await view.set({navigation:'dock'})
  await interact(discover)
  assert.equal(view.tooltip(),undefined)
  assert.equal(discover.layoutReads,reads)
})
