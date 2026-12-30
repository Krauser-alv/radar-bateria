<script setup>
import {computed,nextTick,onUnmounted,onUpdated,ref,watch} from 'vue'
import {ChevronsLeft,ChevronsRight,Palette,X} from 'lucide-vue-next'
import AppearanceChoices from './AppearanceChoices.vue'
import DeviceIcon from './DeviceIcon.vue'
import {t,plural} from './i18n.js'
import {chargeScore,levelText,tone} from './model.js'
import './navigation.css'

const props=defineProps({
  navigation:{type:String,default:'dock'},
  expanded:{type:Boolean,default:false},
  items:{type:Array,default:()=>[]},
  active:{type:String,default:''},
  pending:{type:Number,default:0},
  devices:{type:Array,default:()=>[]},
  name:{type:Function,default:device=>device.name},
  appearance:Object,
  profile:Object,
})
const emit=defineEmits(['navigate','toggle-expanded'])
const rail=computed(()=>props.navigation==='rail')
const visibleDevices=computed(()=>props.devices.filter(device=>device.category!=='internal'))
const pendingLabel=computed(()=>plural('redesign.pending',props.pending))
const showAppearancePopover=ref(false)
const appearanceTrigger=ref(null)
const appearancePopover=ref(null)
const tooltip=ref(null)
let tooltipAnchor=null

function itemTooltip(id,title){
  return id==='discover' && props.pending ? title+' · '+pendingLabel.value : title
}
function tooltipPosition(anchor){
  const rect=anchor.getBoundingClientRect()
  return {left:rect.right+10,top:rect.top+rect.height/2}
}
function showTooltip(event){
  if(!rail.value || props.expanded) return
  if(typeof window!=='undefined' && window.matchMedia?.('(max-width: 630px)').matches) return
  tooltipAnchor=event.currentTarget
  tooltip.value={text:tooltipAnchor.getAttribute('data-tooltip'),...tooltipPosition(tooltipAnchor)}
}
function hideTooltip(){
  tooltipAnchor=null
  tooltip.value=null
}
onUpdated(()=>{
  if(!tooltipAnchor) return
  if(!tooltipAnchor.isConnected){hideTooltip();return}
  const {left,top}=tooltipPosition(tooltipAnchor)
  if(left!==tooltip.value.left || top!==tooltip.value.top){hideTooltip();return}
  tooltip.value.text=tooltipAnchor.getAttribute('data-tooltip')
})
function deviceScore(device){return chargeScore(device.level)}
function deviceTone(device){
  const score=deviceScore(device)
  return device.offline || !Number.isFinite(score) ? 'unknown' : tone(device)
}
function deviceRing(device){
  const score=deviceScore(device)
  return (Number.isFinite(score)?Math.max(0,Math.min(100,score)):0)+' 100'
}
function deviceStatus(device){
  return device.offline?t('navigation.disconnected'):levelText(device.level)
}
function deviceTooltip(device){
  return props.name(device)+' · '+deviceStatus(device)
}
function onPopoverKeydown(event){
  if(event.key!=='Escape') return
  event.preventDefault()
  event.stopPropagation()
  closeAppearancePopover(true)
}
function insideAppearancePopover(target){
  return appearancePopover.value?.contains(target) || appearanceTrigger.value?.contains(target)
}
function onPopoverOutsideClick(event){
  if(!insideAppearancePopover(event.target)){
    const active=typeof document!=='undefined'?document.activeElement:null
    closeAppearancePopover(active===document.body || appearancePopover.value?.contains(active))
  }
}
function onPopoverOutsideFocus(event){
  if(!insideAppearancePopover(event.target)) closeAppearancePopover()
}
function toggleAppearancePopover(){
  hideTooltip()
  if(showAppearancePopover.value){
    closeAppearancePopover(true)
    return
  }
  showAppearancePopover.value=true
  document.addEventListener('keydown',onPopoverKeydown,true)
  document.addEventListener('click',onPopoverOutsideClick,true)
  document.addEventListener('focusin',onPopoverOutsideFocus,true)
  nextTick(()=>{
    if(showAppearancePopover.value) appearancePopover.value?.querySelector('.theme-modes button')?.focus()
  })
}
function closeAppearancePopover(focusTrigger=false){
  if(!showAppearancePopover.value) return
  document.removeEventListener('keydown',onPopoverKeydown,true)
  document.removeEventListener('click',onPopoverOutsideClick,true)
  document.removeEventListener('focusin',onPopoverOutsideFocus,true)
  showAppearancePopover.value=false
  if(focusTrigger) appearanceTrigger.value?.focus()
}
watch([()=>props.navigation,()=>props.expanded,()=>props.active],()=>hideTooltip())
onUnmounted(()=>{
  if(showAppearancePopover.value) closeAppearancePopover()
})
</script>

<template>
  <aside class="sidebar" :class="{'navigation-rail':rail,'navigation-dock':!rail,'rail-expanded':rail&&expanded}" @scroll.capture="hideTooltip">
    <nav class="navigation" :aria-label="t('navigation.sections')">
      <button v-for="[id,title,icon] in items" :key="id" type="button" class="nav-button"
        :class="{'is-active':active===id}" :aria-current="active===id?'page':undefined"
        :aria-label="itemTooltip(id,title)" :data-tooltip="itemTooltip(id,title)"
        @mouseenter="showTooltip" @mouseleave="hideTooltip"
        @focus="showTooltip" @blur="hideTooltip"
        @click="hideTooltip();emit('navigate',id)">
        <component :is="icon" :size="18" aria-hidden="true"/>
        <span class="nav-label">{{title}}</span>
        <span v-if="id==='discover' && pending" class="nav-count" :aria-label="pendingLabel">{{pending}}</span>
      </button>
      <div class="nav-divider" aria-hidden="true"/>
      <div v-if="rail && visibleDevices.length" class="rail-devices" role="group" :aria-label="t('navigation.tracked')" @scroll="hideTooltip">
        <button v-for="device in visibleDevices" :key="device.id" type="button" class="rail-device"
          :data-tone="deviceTone(device)" :data-tooltip="deviceTooltip(device)" :aria-label="deviceTooltip(device)"
          @mouseenter="showTooltip" @mouseleave="hideTooltip"
          @focus="showTooltip" @blur="hideTooltip"
          @click="hideTooltip();emit('navigate','health',device.id)">
          <span class="rail-device-ring">
            <svg class="ring-gauge" viewBox="0 0 26 26" aria-hidden="true">
              <circle cx="13" cy="13" r="11"/>
              <circle class="ring-progress" cx="13" cy="13" r="11" pathLength="100" :stroke-dasharray="deviceRing(device)"/>
            </svg>
            <DeviceIcon :row="device" :size="15"/>
          </span>
          <span class="rail-device-text"><strong>{{name(device)}}</strong><small>{{deviceStatus(device)}}</small></span>
        </button>
      </div>
      <div class="nav-footer">
        <button v-if="rail" type="button" class="rail-expand"
          :aria-label="expanded?t('navigation.collapse'):t('navigation.expand')"
          :data-tooltip="expanded?t('navigation.collapse'):t('navigation.expand')"
          @mouseenter="showTooltip" @mouseleave="hideTooltip"
          @focus="showTooltip" @blur="hideTooltip"
          @click="hideTooltip();emit('toggle-expanded')">
          <component :is="expanded?ChevronsLeft:ChevronsRight" :size="17" aria-hidden="true"/>
          <span class="nav-label">{{expanded?t('navigation.collapse'):t('navigation.expand')}}</span>
        </button>
        <div class="appearance-shortcut-wrap">
          <button class="appearance-shortcut" type="button" ref="appearanceTrigger"
            :aria-expanded="showAppearancePopover" :aria-controls="showAppearancePopover?'appearance-popover':undefined"
            aria-haspopup="dialog" :aria-label="t('appearance.quick')" :data-tooltip="t('appearance.quick')"
            @mouseenter="showTooltip" @mouseleave="hideTooltip"
            @focus="showTooltip" @blur="hideTooltip"
            @click="toggleAppearancePopover()">
            <Palette :size="17" aria-hidden="true"/><span class="nav-label">{{t('appearance.quick')}}</span>
          </button>
          <div v-if="showAppearancePopover" id="appearance-popover" ref="appearancePopover" class="appearance-popover" role="dialog" aria-labelledby="appearance-title">
            <div class="popover-header">
              <strong id="appearance-title">{{t('appearance.quick')}}</strong>
              <button class="popover-close" type="button" @click="closeAppearancePopover(true)" :aria-label="t('ui.cerrar')">
                <X :size="16" aria-hidden="true"/>
              </button>
            </div>
            <AppearanceChoices :model-value="appearance" :profile="profile" compact/>
          </div>
        </div>
      </div>
    </nav>
    <div v-if="tooltip" class="rail-tooltip" role="tooltip" :style="{left:tooltip.left+'px',top:tooltip.top+'px'}">{{tooltip.text}}</div>
  </aside>
</template>
