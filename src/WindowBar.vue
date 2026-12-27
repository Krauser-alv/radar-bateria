<script setup>
import {t} from './i18n.js'
import {computed,onMounted,onUnmounted,ref} from 'vue'
import {isTauri} from '@tauri-apps/api/core'
import {getCurrentWindow} from '@tauri-apps/api/window'
import {Copy,Minus,Square,X} from 'lucide-vue-next'
import {version} from '../package.json'
import {appName} from './model.js'
import BrandMark from './BrandMark.vue'
defineProps({icon:String})

const emit=defineEmits(['error','minimized'])
const windowHandle=isTauri()?getCurrentWindow():null
const title=computed(()=>import.meta.env.DEV?t('review.title',{version}):appName)
const maximized=ref(false)
const maximizeLabel=computed(()=>maximized.value?t('ui.restaurar'):t('ui.maximizar'))
const listeners=[]
let mounted=false,stateTimer,stateRequest=0

async function control(action){
  try{
    await windowHandle?.[action]()
    if(action==='minimize') scheduleWindowState()
  }catch(error){emit('error',error)}
}

async function syncWindowState(){
  const request=++stateRequest
  const [isMaximized,isMinimized]=await Promise.all([windowHandle.isMaximized(),windowHandle.isMinimized()])
  if(mounted && request===stateRequest){
    maximized.value=isMaximized
    emit('minimized',isMinimized)
  }
}
function scheduleWindowState(){
  if(!mounted) return
  clearTimeout(stateTimer)
  stateTimer=setTimeout(()=>syncWindowState().catch(error=>emit('error',error)),70)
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
  }catch(error){emit('error',error)}
})
onUnmounted(()=>{
  mounted=false
  clearTimeout(stateTimer)
  document.removeEventListener('visibilitychange',scheduleWindowState)
  for(const stop of listeners) stop()
})
</script>

<template>
  <header class="window-bar" data-tauri-drag-region>
    <BrandMark class="window-logo" :variant="icon" :size="16" data-tauri-drag-region/>
    <span data-tauri-drag-region>{{title}}</span>
    <div v-if="windowHandle" class="window-controls">
      <button type="button" :title="t('ui.minimizar')" :aria-label="t('ui.minimizar')" @click="control('minimize')"><Minus :size="13"/></button>
      <button type="button" :title="maximizeLabel" :aria-label="maximizeLabel" @click="control('toggleMaximize')">
        <component :is="maximized?Copy:Square" :size="12"/>
      </button>
      <button type="button" class="window-close" :title="t('ui.cerrar')" :aria-label="t('ui.cerrar')" @click="control('close')"><X :size="13"/></button>
    </div>
  </header>
</template>
