<template>
  <header class="window-bar" data-tauri-drag-region>
    <div class="window-brand" data-tauri-drag-region>
      <BrandMark :variant="icon" :size="21"/>
      <span>{{appName}}</span>
    </div>
    <div class="window-drag" data-tauri-drag-region/>
    <QuickCommands :devices="devices" :device-name="deviceName" :native="!!windowHandle" :linux="linux" @navigate="(id,deviceId,settingId)=>emit('navigate',id,deviceId,settingId)"/>
    <div v-if="windowHandle" class="window-controls">
      <button type="button" :title="t('ui.minimizar')" :aria-label="t('ui.minimizar')" @click="control('minimize')"><Minus :size="13"/></button>
      <button type="button" :title="maximizeLabel" :aria-label="maximizeLabel" @click="control('toggleMaximize')">
        <component :is="maximized?Copy:Square" :size="12"/>
      </button>
      <button type="button" class="window-close" :title="t('ui.cerrar')" :aria-label="t('ui.cerrar')" @click="control('close')"><X :size="13"/></button>
    </div>
  </header>
</template>

<script setup>
import {t} from './i18n.js'
import {computed,onMounted,onUnmounted,ref} from 'vue'

import {getCurrentWindow} from '@tauri-apps/api/window'
import {Copy,Minus,Square,X} from 'lucide-vue-next'
import BrandMark from './BrandMark.vue'
import QuickCommands from './QuickCommands.vue'
import { isTauri } from '@tauri-apps/api/core'
import {appName} from './model.js'

defineProps({
  icon:{type:String,default:'bolt'},
  devices:{type:Array,default:()=>[]},
  deviceName:Function,
  linux:Boolean,
})

const emit=defineEmits(['error','minimized','navigate'])
const windowHandle=isTauri()?getCurrentWindow():null
const maximized=ref(false)
const maximizeLabel=computed(()=>maximized.value?t('ui.restaurar'):t('ui.maximizar'))
const listeners=[]
let mounted=false,stateTimer,stateRequest=0

async function control(action){
  try{
    await windowHandle?.[action]()
    if(action!=='close') scheduleWindowState()
  }catch(error){if(mounted) emit('error',error)}
}

async function syncWindowState(){
  const request=++stateRequest
  try {
    const [isMaximized,isMinimized]=await Promise.all([windowHandle.isMaximized(),windowHandle.isMinimized()])
    if(mounted && request===stateRequest){
      maximized.value=isMaximized
      emit('minimized',isMinimized)
    }
  }catch(error){if(mounted && request===stateRequest) emit('error',error)}
}
function scheduleWindowState(){
  if(!mounted) return
  stateRequest++
  clearTimeout(stateTimer)
  stateTimer=setTimeout(syncWindowState,70)
}

onMounted(async()=>{
  if(!windowHandle) return
  mounted=true
  document.addEventListener('visibilitychange',scheduleWindowState)
  try {
    for(const subscribe of [windowHandle.onResized,windowHandle.onFocusChanged]){
      const stop=await subscribe.call(windowHandle,scheduleWindowState)
      if(!mounted){stop();return}
      listeners.push(stop)
    }
    await syncWindowState()
  }catch(error){if(mounted) emit('error',error)}
})
onUnmounted(()=>{
  mounted=false
  clearTimeout(stateTimer)
  document.removeEventListener('visibilitychange',scheduleWindowState)
  for(const stop of listeners) stop()
})
</script>

<style scoped>
.window-bar {
  grid-column: 1 / -1;
  grid-row: 1;
  height: 46px;
  min-width: 0;
  margin-inline: 0;
  padding-inline: 12px;
  gap: 8px;
  box-sizing: border-box;
}
.window-brand {
  display: flex;
  flex: none;
  align-items: center;
  gap: 7px;
  white-space: nowrap;
  font-size: 13px;
  font-weight: 650;
  letter-spacing: -.025em;
}
.window-brand > * { pointer-events: none; }
.window-brand svg { color: var(--accent); flex: none; }
.window-drag { flex: 1 1 auto; align-self: stretch; min-width: 0; }
.window-controls { flex: none; margin-left: 0; }
@media (max-width: 520px) {
  .window-bar { padding-inline: 8px; gap: 5px; }
  .window-brand { font-size: 12px; gap: 5px; }
  .window-controls { gap: 3px; }
  .window-controls button { width: 27px; }
}
</style>
