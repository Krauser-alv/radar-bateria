<script setup>
import {t,plural} from './i18n.js'
import {computed} from 'vue'
import MicStatus from './MicStatus.vue'
import DeviceIcon from './DeviceIcon.vue'
import {levelText,tone} from './model.js'
const props=defineProps({rows:{type:Array,default:()=>[]},profile:Object,layout:Object,extra:{type:Number,default:0},opacity:{type:Number,default:100}})
const styles=computed(()=>({
  '--widget-zoom':props.profile.size/100,
  opacity:props.opacity/100,
  ...(props.layout ? {gridTemplateColumns:'repeat('+props.layout.cols+', minmax(0, 1fr))'} : {}),
}))
function caption(row) {
  const prefix=row.charging?'⚡':row.low?'!':''
  if(props.profile.style===2) return row.charging?'⚡':'●'
  if(row.level?.percent!==undefined) return `${prefix}${row.level.percent}%`
  if(row.level?.tier!==undefined) return `${prefix}≈${[5,35,65,100][row.level.tier]}%`
  return '↕'
}
</script>

<template>
  <div class="readings" :class="['style-'+profile.style, {horizontal:profile.horizontal, fixed:layout}]" :data-theme="profile.theme.mode" :style="styles">
    <div v-for="row in rows" :key="row.id" class="reading" :class="{'with-mic':row.mic_muted!=null}" :data-tone="tone(row)" :aria-label="row.name+', '+levelText(row.level)+(row.charging?t('ui.cargando_3'):'')">
      <DeviceIcon :row="row" class="reading-icon"/>
      <span v-if="profile.style===1" class="reading-name" :title="row.name">{{row.name}}</span>
      <strong>{{caption(row)}}</strong>
      <MicStatus :muted="row.mic_muted"/>
    </div>
    <div v-if="extra" class="reading more">+{{plural('indicator.devices',extra)}}</div>
  </div>
</template>
