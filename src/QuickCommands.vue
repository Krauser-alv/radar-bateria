<script setup>
import {computed,nextTick,onMounted,onUnmounted,ref} from 'vue'
import {Activity,BatteryMedium,Bell,Database,History,LifeBuoy,Monitor,Palette,Plus,RefreshCw,Search,Settings2,X} from 'lucide-vue-next'
import {t} from './i18n.js'
import {searchSettings} from './settingsSearch.js'

const props=defineProps({
  devices:{type:Array,default:()=>[]},
  deviceName:Function,
  native:Boolean,
  linux:Boolean,
})
const emit=defineEmits(['navigate'])
const opened=ref(false),query=ref(''),selected=ref(0)
const trigger=ref(null),dialog=ref(null),searchInput=ref(null),list=ref(null)
let previousFocus
const sections=[
  ['devices','ui.dispositivos',BatteryMedium],['discover','ui.anadir_dispositivo',Plus],
  ['health','ui.salud_de_bateria',Activity],['settings','ui.ajustes',Settings2],
  ['appearance','ui.apariencia',Palette,true],['indicator','ui.indicador_flotante',Monitor,true],
  ['notifications','ui.notificaciones',Bell,true],['monitoring','redesign.monitoring',RefreshCw,true],
  ['data','redesign.storage',Database,true],['support','redesign.support',LifeBuoy,true],
  ['history','ui.historial',History],
]
const iconFor=Object.fromEntries(sections.map(([id,,icon])=>[id,icon]))
const normalize=text=>text.normalize('NFD').replace(/\p{Diacritic}/gu,'').toLocaleLowerCase()
const groups=computed(()=>{
  const terms=normalize(query.value.trim()).split(/\s+/).filter(Boolean)
  let index=0
  const settingItems=searchSettings(query.value,{native:props.native,linux:props.linux}).map(item=>({
    ...item,id:item.category,icon:iconFor[item.category] ?? Settings2,prefiltered:true,
  }))
  const sectionItems=sections.filter(([id])=>props.native || id!=='data')
    .filter(([id])=>!settingItems.some(item=>item.category===id))
    .map(([id,label,icon,category])=>({
      key:id,id,icon,label:t(label),context:category?t('ui.ajustes'):'',
    }))
  const deviceItems=props.devices.map(device=>({
    key:'device:'+device.id,id:'health',deviceId:device.id,icon:BatteryMedium,
    label:props.deviceName?.(device)||device.name,context:t('ui.salud_de_bateria'),
  }))
  return [
    {label:t('navigation.sections'),items:sectionItems},
    {label:t('ui.ajustes'),items:settingItems},
    {label:t('navigation.tracked'),items:deviceItems},
  ].map(group=>({
    label:group.label,
    items:group.items.filter(item=>{
      if(item.prefiltered) return true
      const text=normalize([item.label,item.context].filter(Boolean).join(' '))
      return terms.every(term=>text.includes(term))
    }).map(item=>({...item,index:index++})),
  })).filter(group=>group.items.length>0)
})
const results=computed(()=>groups.value.flatMap(group=>group.items))
const activeIndex=computed(()=>Math.min(selected.value,results.value.length-1))
const activeId=computed(()=>activeIndex.value>=0?'quick-command-'+activeIndex.value:undefined)

function canOpen(){
  return !opened.value && !trigger.value?.closest('[inert]') &&
    !document.querySelector('dialog[open], [role="dialog"][aria-modal="true"]')
}
async function openCommands(){
  if(!canOpen()) return
  previousFocus=document.activeElement
  query.value=''
  selected.value=0
  opened.value=true
  await nextTick()
  if(!opened.value || !dialog.value) return
  dialog.value.showModal()
  searchInput.value?.focus()
}
function closeCommands(focus='previous'){
  if(!opened.value) return
  dialog.value?.close()
  opened.value=false
  if(focus==='previous' && previousFocus?.isConnected && previousFocus!==document.body){
    previousFocus.focus()
  }else if(focus!=='none'){
    trigger.value?.focus()
  }
  previousFocus=null
}
function activate(item){
  if(!item) return
  closeCommands('trigger')
  if(item.settingId) emit('navigate',item.id,item.deviceId,item.settingId)
  else emit('navigate',item.id,item.deviceId)
}
function moveSelection(step){
  const count=results.value.length
  if(!count) return
  selected.value=(activeIndex.value+step+count)%count
  nextTick(()=>list.value?.querySelector('[aria-selected="true"]')?.scrollIntoView({block:'nearest'}))
}
function onQueryKey(event){
  if(event.isComposing) return
  if(event.key==='ArrowDown' || event.key==='ArrowUp'){
    event.preventDefault()
    moveSelection(event.key==='ArrowDown'?1:-1)
  }else if(event.key==='Enter'){
    event.preventDefault()
    activate(results.value[activeIndex.value])
  }
}
function onShortcut(event){
  if(event.defaultPrevented || event.isComposing || event.repeat || !event.ctrlKey ||
    event.altKey || event.shiftKey || event.metaKey || event.key.toLowerCase()!=='k') return
  if(event.target?.closest?.('input, textarea, select, [contenteditable]:not([contenteditable="false"]), [role="textbox"]') || !canOpen()) return
  event.preventDefault()
  void openCommands()
}
function onVisibilityChange(){
  if(document.hidden) closeCommands('none')
}
onMounted(()=>{
  document.addEventListener('keydown',onShortcut)
  document.addEventListener('visibilitychange',onVisibilityChange)
})
onUnmounted(()=>{
  document.removeEventListener('keydown',onShortcut)
  document.removeEventListener('visibilitychange',onVisibilityChange)
})
</script>

<template>
  <button ref="trigger" type="button" class="command-trigger" :title="t('navigation.search')+' (Ctrl+K)'"
    :aria-label="t('navigation.search')" aria-keyshortcuts="Control+K" aria-haspopup="dialog"
    :aria-expanded="opened" :aria-controls="opened?'quick-commands':undefined" @click="openCommands">
    <Search :size="15" aria-hidden="true"/>
    <span>{{t('navigation.search')}}</span>
    <kbd>Ctrl K</kbd>
  </button>
  <dialog v-if="opened" id="quick-commands" ref="dialog" class="command-dialog" :aria-label="t('navigation.search')"
    @cancel.prevent="closeCommands()" @click.self="closeCommands()">
    <div class="command-search">
      <Search :size="19" aria-hidden="true"/>
      <input ref="searchInput" v-model="query" type="text" role="combobox" aria-autocomplete="list" aria-expanded="true"
        aria-controls="quick-command-results" :aria-activedescendant="activeId" :aria-label="t('navigation.search')"
        :placeholder="t('navigation.search')" autocomplete="off" @input="selected=0" @keydown="onQueryKey"/>
      <button type="button" class="command-close" :aria-label="t('ui.cerrar')" :title="t('ui.cerrar')" @click="closeCommands()">
        <X :size="17" aria-hidden="true"/>
      </button>
    </div>
    <div id="quick-command-results" ref="list" class="command-results" role="listbox" :aria-label="t('navigation.search')">
      <div v-for="group in groups" :key="group.label" class="command-group" role="group" :aria-label="group.label">
        <div class="command-group-label" aria-hidden="true">{{group.label}}</div>
        <div v-for="item in group.items" :id="'quick-command-'+item.index" :key="item.key" class="command-option"
          role="option" :aria-selected="activeIndex===item.index" @pointermove="selected=item.index" @click="activate(item)">
          <component :is="item.icon" :size="17" aria-hidden="true"/>
          <span>{{item.label}}</span>
          <small v-if="item.context">{{item.context}}</small>
        </div>
      </div>
    </div>
    <p v-if="!results.length" class="command-empty" role="status">{{t('navigation.no_results')}}</p>
  </dialog>
</template>

<style scoped>
.command-trigger {
  min-height: 30px;
  display: inline-flex;
  align-items: center;
  flex: none;
  gap: 7px;
  padding-inline: 9px;
  color: var(--muted);
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 7px;
  white-space: nowrap;
  font-size: 12px;
}
.command-trigger:hover { color: var(--text); border-color: var(--accent); }
.command-trigger svg { flex: none; }
.command-trigger kbd {
  padding: 2px 4px;
  background: var(--panel);
  border: 1px solid var(--border);
  border-radius: 4px;
  font: inherit;
  font-size: 10px;
  line-height: 1.1;
}
.command-dialog {
  width: min(490px, calc(100vw - 24px));
  max-height: min(76vh, 540px);
  margin: clamp(14px, 9vh, 72px) auto auto;
  padding: 0;
  overflow: hidden;
  flex-direction: column;
  color: var(--text);
  background: var(--panel);
  border: 1px solid var(--border);
  border-radius: 12px;
  box-shadow: 0 18px 54px #0004;
  box-sizing: border-box;
}
.command-dialog[open] { display: flex; }
.command-dialog::backdrop { background: #0006; }
.command-search {
  display: flex;
  align-items: center;
  flex: none;
  gap: 10px;
  padding: 12px 14px;
  color: var(--muted);
  border-bottom: 1px solid var(--border);
}
.command-search > svg { flex: none; }
.command-search input {
  min-width: 0;
  flex: 1;
  min-height: 32px;
  padding: 4px 3px;
  background: transparent;
  color: var(--text);
  border: 0;
  font: inherit;
  font-size: 14px;
}
.command-search:focus-within { border-color: var(--accent); }
.command-search input:focus-visible { outline: none; }
.command-search input::placeholder { color: var(--muted); opacity: 1; }
.command-close {
  display: grid;
  place-items: center;
  flex: none;
  width: 28px;
  height: 28px;
  padding: 0;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--muted);
}
.command-close:hover { background: var(--surface); color: var(--text); }
.command-results { min-height: 0; padding: 6px; overflow-y: auto; }
.command-group + .command-group { margin-top: 7px; }
.command-group-label { padding: 6px 8px 4px; color: var(--muted); font-size: 11px; font-weight: 650; }
.command-option {
  display: flex;
  align-items: center;
  gap: 9px;
  min-height: 36px;
  padding: 7px 9px;
  border: 1px solid transparent;
  border-radius: 7px;
  color: var(--text);
  cursor: pointer;
}
.command-option > svg { flex: none; color: var(--muted); }
.command-option span { flex: 1; min-width: 0; overflow-wrap: anywhere; font-size: 13px; }
.command-option small { flex: none; color: var(--muted); font-size: 11px; }
.command-option[aria-selected="true"] { background: var(--surface); border-color: var(--accent); }
.command-option[aria-selected="true"] > svg { color: var(--accent); }
.command-empty { padding: 12px 16px 18px; margin: 0; text-align: center; color: var(--muted); }
@media (max-width: 520px) {
  .command-trigger { width: 31px; padding: 0; justify-content: center; }
  .command-trigger span, .command-trigger kbd { display: none; }
  .command-option small { max-width: 40%; overflow-wrap: anywhere; text-align: right; }
}
</style>
