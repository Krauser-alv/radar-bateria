<script setup>
import {computed} from 'vue'
import {Activity,ChevronDown,ChevronRight,Clock3,History as HistoryIcon,Zap} from 'lucide-vue-next'
import DeviceIconPicker from './DeviceIconPicker.vue'
import {labels,levelText,tone} from './model.js'

const props=defineProps({
  device:Object,options:Object,readingAge:String,chart:Object,historyUnavailable:String,
  historyEnabled:Boolean,manualOrder:Boolean,notifyStale:Boolean,canConfigure:Boolean,
  canMoveUp:Boolean,canMoveDown:Boolean,
})
defineEmits(['option','open-history','open-health','manual-level','move','threshold'])

const name=computed(()=>props.options.alias || props.device.name)
const chargeWidth=computed(()=>{
  const level=props.device.level
  if(typeof level?.percent==='number') return level.percent
  if(typeof level?.tier==='number') return (level.tier+1)*25
  return 0
})
const runtime=computed(()=>props.historyEnabled?props.chart?.runtime:null)
const runtimeLabel=computed(()=>{
  const level=props.device.level
  if(level?.percent<=10 || level?.tier===0) return 'Batería en reserva'
  if(!runtime.value) return props.historyEnabled?'Calculando autonomía':'Historial desactivado'
  const low=duration(runtime.value.low_minutes), high=duration(runtime.value.high_minutes)
  return '≈ '+(low===high?low:low+' – '+high)
})
const sparkline=computed(()=>{
  const values=props.historyEnabled?props.chart?.values:null
  return values?.length>1?values.map((value,index)=>index*200/(values.length-1)+','+(26-value*.24)).join(' '):''
})

function duration(minutes){
  if(minutes<=0) return '<1 min'
  const days=Math.floor(minutes/1440),hours=Math.floor(minutes/60)%24
  if(days) return hours?days+' d '+hours+' h':days+' d'
  if(hours) return minutes%60?hours+' h '+minutes%60+' min':hours+' h'
  return minutes+' min'
}
</script>

<template>
  <details class="device-card" :class="{'device-offline':device.offline}" :data-tone="device.offline?undefined:tone(device)" :draggable="manualOrder">
    <summary class="device-card-summary">
      <span class="card-title">
        <DeviceIconPicker :device="device" :name="name" :model-value="options.icon" @update:model-value="$emit('option','icon',$event)"/>
        <strong>{{name}}</strong>
        <span class="device-more" aria-hidden="true"><ChevronDown :size="16"/></span>
      </span>
      <div v-if="!device.offline" class="charge-reading">
        <span class="charge-value" :class="{'text-level':device.level?.percent===undefined}">
          <Zap v-if="device.charging" :size="14"/>{{device.level?.percent===undefined?levelText(device.level):device.level.percent+'%'}}
        </span>
        <small>{{device.charging?'Cargando':device.source==='manual'?'Lectura manual':device.source==='internal' && device.level==='unknown'?'Sin lectura reciente':readingAge}}</small>
      </div>
      <div v-if="device.level?.percent!==undefined || device.level?.tier!==undefined" class="charge-track" aria-hidden="true"><span :style="{width:chargeWidth+'%'}"></span></div>
      <div v-if="!device.offline && !device.charging && device.level!=='wired' && device.level!=='unknown' && device.source!=='manual' && device.source!=='internal'" class="device-runtime" :class="{'has-runtime':runtime}"
        :title="runtime && (runtime.recent?'Estimación según la descarga reciente':'Estimación según varios ciclos de descarga')">
        <Clock3 :size="14" aria-hidden="true"/>
        <div><strong>{{runtimeLabel}}</strong><small v-if="runtime">Hasta {{runtime.target==='Crítica'?'nivel crítico':'el '+runtime.target}}</small></div>
      </div>
    </summary>
    <div class="device-settings">
      <label class="field">Nombre personalizado<input maxlength="80" :value="options.alias" :placeholder="device.name" @change="$emit('option','alias',$event.target.value.trim())"/></label>
      <div class="device-actions" v-if="device.source!=='manual'">
        <button type="button" class="device-action-button card-history-button" :disabled="Boolean(historyUnavailable)"
          :aria-describedby="historyUnavailable?'history-unavailable-'+device.id:undefined" @click="$emit('open-history')">
          <HistoryIcon :size="15" aria-hidden="true"/> Ver historial
          <ChevronRight v-if="!historyUnavailable" class="card-history-arrow" :size="15" aria-hidden="true"/>
        </button>
        <small v-if="historyUnavailable" :id="'history-unavailable-'+device.id">{{historyUnavailable}}</small>
      </div>
      <button type="button" class="device-action-button card-history-button" @click="$emit('open-health')">
        <Activity :size="15" aria-hidden="true"/> Salud de batería
        <ChevronRight class="card-history-arrow" :size="15" aria-hidden="true"/>
      </button>
      <svg v-if="sparkline" class="sparkline" viewBox="0 0 200 28" preserveAspectRatio="none" role="img" aria-label="Tendencia reciente de batería"><polyline :points="sparkline"/></svg>
      <label v-if="device.source==='manual'" class="field">Nivel de batería (%)<input type="number" min="0" max="100" :value="device.level.percent" @change="$emit('manual-level',$event)"/></label>
      <div v-if="manualOrder" class="actions">
        <button class="button" :disabled="!canMoveUp" @click="$emit('move',-1)">Subir</button>
        <button class="button" :disabled="!canMoveDown" @click="$emit('move',1)">Bajar</button>
      </div>
      <label v-if="historyEnabled && notifyStale" class="field">Aviso de lectura antigua
        <select :value="options.stale_days ?? ''" @change="$emit('option','stale_days',$event.target.value===''?null:Number($event.target.value))">
          <option value="">General</option><option value="0">Desactivado</option>
          <option v-for="days in 14" :key="days" :value="days">{{days}} d</option>
        </select>
      </label>
      <details v-if="canConfigure" class="advanced device-options">
        <summary>Más opciones <ChevronDown :size="14"/></summary>
        <label class="field">Aviso de batería baja
          <select v-if="device.level?.tier!==undefined" :value="options.threshold ?? ''" @change="$emit('threshold',$event.target.value)"><option value="">General</option><option v-for="(title,i) in labels" :key="title" :value="i">{{title}}</option></select>
          <input v-else type="number" min="0" max="100" placeholder="General" :value="options.threshold" @change="$emit('threshold',$event.target.value)"/>
        </label>
        <button type="button" class="button hide-device" @click="$emit('option','hidden',true)">Ocultar dispositivo</button>
      </details>
      <button v-else type="button" class="button hide-device" @click="$emit('option','hidden',true)">Ocultar dispositivo</button>
    </div>
  </details>
</template>
