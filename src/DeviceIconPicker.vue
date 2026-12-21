<script setup>
import {t} from './i18n.js'
import {computed,nextTick,onUnmounted,ref,useId} from 'vue'
import DeviceIcon from './DeviceIcon.vue'
import {kinds} from './model.js'

defineProps({device:Object,name:String})
const model=defineModel({type:String,default:''})
const panelId=useId(),open=ref(false),trigger=ref(null),panel=ref(null)
const options=computed(()=>[['',t('ui.segun_dispositivo')],...Object.entries(kinds.value)])
let events

function place(){
  const anchor=trigger.value.getBoundingClientRect()
  const bounds=trigger.value.closest('.workspace').getBoundingClientRect()
  if(anchor.bottom<=bounds.top || anchor.top>=bounds.bottom){
    close()
    return
  }
  const inset=8, gap=5
  const menu=panel.value
  const top=bounds.top+inset
  const bottom=bounds.bottom-inset
  menu.style.maxHeight=(bottom-top)+'px'
  const below=bottom-anchor.bottom-gap
  const above=anchor.top-gap-top
  const opensUp=below<menu.offsetHeight && above>below
  const idealTop=opensUp?anchor.top-gap-menu.offsetHeight:anchor.bottom+gap
  menu.style.top=Math.max(top,Math.min(idealTop,bottom-menu.offsetHeight))+'px'
  menu.style.left=Math.max(bounds.left+inset,Math.min(anchor.left,bounds.right-inset-menu.offsetWidth))+'px'
  menu.dataset.side=opensUp?'top':'bottom'
}

async function toggle(){
  if(open.value) return close(true)
  open.value=true
  await nextTick()
  if(!panel.value) return
  panel.value.showPopover()
  place()
  if(!open.value) return
  events=new AbortController()
  const {signal}=events
  window.addEventListener('resize',place,{signal})
  window.addEventListener('scroll',place,{capture:true,passive:true,signal})
  document.addEventListener('pointerdown',event=>{
    if(!trigger.value.contains(event.target) && !panel.value.contains(event.target)) close()
  },{signal})
  panel.value.querySelector('[aria-pressed="true"]')?.focus({preventScroll:true})
}
function close(restoreFocus=false){
  events?.abort()
  open.value=false
  panel.value?.hidePopover()
  if(restoreFocus) trigger.value?.focus({preventScroll:true})
}
function choose(icon){
  model.value=icon
  close(true)
}
function leave(event){
  if(open.value && !event.currentTarget.contains(event.relatedTarget)) close()
}
function escape(event){
  if(!open.value) return
  event.stopPropagation()
  event.preventDefault()
  close(true)
}
onUnmounted(()=>events?.abort())
</script>

<template>
  <span class="icon-picker" @focusout="leave" @keydown.esc="escape">
    <button ref="trigger" type="button" class="device-icon icon-trigger" :aria-label="t('device.icon_for',{name})" :title="t('ui.cambiar_icono')"
      :aria-expanded="open" :aria-controls="open?panelId:undefined" @click.stop.prevent="toggle" @dragstart.stop.prevent>
      <DeviceIcon :row="{category:device.category,icon:model}" :size="15"/>
    </button>
    <span v-if="open" :id="panelId" ref="panel" popover="manual" class="icon-options" role="group" :aria-label="t('ui.iconos_del_dispositivo')" @click.stop>
      <button v-for="[icon,label] in options" :key="icon" type="button" :aria-pressed="model===icon" @click.stop.prevent="choose(icon)">
        <DeviceIcon :row="{category:device.category,icon}" :size="16"/> {{label}}
      </button>
    </span>
  </span>
</template>
