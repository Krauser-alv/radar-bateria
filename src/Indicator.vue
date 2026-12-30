<script setup>
import {t,plural} from './i18n.js'
import {computed} from 'vue'
import MicStatus from './MicStatus.vue'
import DeviceIcon from './DeviceIcon.vue'
import {chargeScore,levelText,tone} from './model.js'
import {formatRuntimeRange} from './formatDuration.js'
const props=defineProps({rows:{type:Array,default:()=>[]},profile:Object,layout:Object,extra:{type:Number,default:0},opacity:{type:Number,default:100}})
const styles=computed(()=>({
  '--widget-zoom':props.profile.size/100,
  ...(props.layout ? {gridTemplateColumns:'repeat('+props.layout.cols+', minmax(0, 1fr))'} : {}),
}))
const boosted=row=>props.profile.smart && !row.charging && tone(row)==='critical'
const charge=row=>chargeScore(row.level) ?? 0
function runtime(row){
  if(row.charging)return t('ui.cargando_2')
  const estimate=row.runtime
  if(!estimate)return t('redesign.hud_calculating')
  return formatRuntimeRange(estimate.low_minutes,estimate.high_minutes,false,'–')
}
function caption(row) {
  const prefix=row.charging?'⚡':row.low?'!':''
  if(row.level?.percent!==undefined) return `${prefix}${row.level.percent}%`
  if(row.level?.tier!==undefined) return prefix+levelText(row.level)
  return '↕'
}
</script>

<template>
  <div class="readings" :class="['style-'+profile.style, {horizontal:profile.horizontal, fixed:layout}]" :data-theme="profile.theme.mode" :style="styles">
    <div v-for="row in rows" :key="row.id" class="reading" :style="{opacity:boosted(row)?1:opacity/100}" :class="{boosted:boosted(row),'with-mic':row.mic_muted!=null}" :data-tone="tone(row)" :aria-label="row.name+', '+levelText(row.level)+(row.charging?t('ui.cargando_3'):'')">
      <span class="reading-ring"><svg class="charge-gauge" viewBox="0 0 26 26" aria-hidden="true"><circle cx="13" cy="13" r="11"/><circle class="ring-charge" cx="13" cy="13" r="11" pathLength="100" :stroke-dasharray="charge(row)+' 100'"/></svg><DeviceIcon :row="row" class="reading-icon"/></span>
      <span v-if="profile.style!==2" class="reading-name" :title="row.name">{{row.name}}</span>
      <strong>{{caption(row)}}</strong>
      <MicStatus :muted="row.mic_muted"/>
      <div v-if="profile.style===1" class="reading-detail"><span class="reading-meter"><i :style="{width:charge(row)+'%'}"/></span><small>{{runtime(row)}}</small></div>
    </div>
    <div v-if="extra" class="reading more" :style="{opacity:opacity/100}">+{{plural('indicator.devices',extra)}}</div>
  </div>
</template>
