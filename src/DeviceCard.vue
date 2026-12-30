<script setup>
import {method,readingSource} from './readingSource.js'
import {t} from './i18n.js'
import {computed} from 'vue'
import {Activity,ChevronDown,ChevronRight,Clock3,History as HistoryIcon,Zap} from 'lucide-vue-next'
import MicStatus from './MicStatus.vue'
import DeviceIconPicker from './DeviceIconPicker.vue'
import {chargeScore,displayName,kinds,labels,levelText,tone} from './model.js'
import {formatRuntimeRange} from './formatDuration.js'

const props=defineProps({
  micMuted:{type:Boolean,default:null},device:Object,options:Object,readingAge:String,lastSeen:String,chart:Object,historyUnavailable:String,
  historyEnabled:Boolean,manualOrder:Boolean,notifyStale:Boolean,canConfigure:Boolean,
  canMoveUp:Boolean,canMoveDown:Boolean,manualReading:Object,
})
defineEmits(['option','open-history','open-health','manual-level','battery-mode','move','threshold'])

const name=computed(()=>displayName(props.device,props.options))
const deviceMethod=computed(()=>method(props.device) || (props.device.offline?kinds.value[props.device.category]:''))
const lastReading=computed(()=>props.device.offline && props.lastSeen?t('redesign.last_seen',{date:props.lastSeen}):'')
const status=computed(()=>{
  if(props.device.offline || props.device.category==='internal' || props.device.source==='manual' || props.device.charging)return ''
  const level=props.device.level
  return level?.percent!==undefined || level?.tier!==undefined?t('redesign.battery.'+tone(props.device)):''
})
const runtime=computed(()=>props.historyEnabled?props.chart?.runtime:null)
const runtimeLabel=computed(()=>{
  const level=props.device.level
  if(level?.percent<=10 || level?.tier===0) return t('ui.bateria_en_reserva')
  if(!runtime.value) return props.historyEnabled?t('ui.calculando_autonomia'):t('ui.historial_desactivado')
  return formatRuntimeRange(runtime.value.low_minutes,runtime.value.high_minutes)
})
const sparkline=computed(()=>{
  const values=props.historyEnabled?props.chart?.values:null
  return values?.length>1?values.map((value,index)=>index*200/(values.length-1)+','+(26-value*.24)).join(' '):''
})
// Only supported headsets expose a microphone. Confirmed states win; a compatible
// headset without a sample shows the distinct unknown state.
const micState=computed(()=>props.micMuted!=null?props.micMuted:props.device.source==='logitech_g733'?null:undefined)

</script>

<template>
  <details class="device-card" :class="{'device-offline':device.offline}" :data-tone="device.offline?undefined:tone(device)" :draggable="manualOrder">
    <summary class="device-card-summary">
      <span class="card-title">
        <DeviceIconPicker :device="device" :name="name" :model-value="options.icon" @update:model-value="$emit('option','icon',$event)"/>
        <span class="device-identity">
          <strong :title="name">{{name}}</strong>
          <small v-if="deviceMethod || status || lastReading">
            <span v-if="deviceMethod" :class="{'method-with-status':status}">{{deviceMethod}}{{status || lastReading?' · ':''}}</span><span v-if="status" class="device-battery-status">{{status}}</span><template v-else>{{lastReading}}</template>
          </small>
        </span>
        <span class="device-more" aria-hidden="true"><ChevronDown :size="16"/></span>
      </span>
      <div v-if="!device.offline" class="charge-reading">
        <span class="charge-value" :class="{'text-level':device.level?.percent===undefined}">
          <Zap v-if="device.charging" :size="14"/>{{device.level?.percent===undefined?levelText(device.level):device.level.percent+'%'}}
          <MicStatus v-if="micState!==undefined" :muted="micState" :show-unknown="micState===null"/>
        </span>
        <small v-if="device.charging">{{t('ui.cargando_2')}}</small>
        <small v-else-if="device.source==='manual'">{{t('ui.lectura_manual')}}</small>
        <small v-else-if="device.level==='unknown'">{{device.connection==='usb_receiver'?t('discover.receiver'):t('ui.sin_lectura_reciente')}}</small>
        <small v-else>{{readingAge}}</small>
      </div>
      <div v-if="device.level?.percent!==undefined || device.level?.tier!==undefined" class="charge-track" aria-hidden="true"><span :style="{width:chargeScore(device.level)+'%'}"></span></div>
      <div v-if="!device.offline && !device.charging && device.level!=='wired' && device.level!=='unknown' && device.source!=='manual' && device.source!=='internal'" class="device-runtime" :class="{'has-runtime':runtime}"
        :title="runtime && (runtime.recent?t('ui.estimacion_segun_la_descarga_reciente'):t('ui.estimacion_segun_varios_ciclos_de_descarga'))">
        <Clock3 :size="14" aria-hidden="true"/>
        <div><strong>{{runtimeLabel}}</strong><small v-if="runtime">{{t('ui.hasta')}} {{runtime.target==='Crítica'?t('ui.nivel_critico'):runtime.target}}</small>
          <small v-else-if="historyEnabled && device.level?.percent>10">{{t('ui.se_necesitan_mas_sesiones_comparables_para_evaluar_la_autonomia')}}</small>
        </div>
        <svg v-if="sparkline" class="sparkline runtime-sparkline" viewBox="0 0 200 28" preserveAspectRatio="none" role="img" :aria-label="t('ui.tendencia_reciente_de_bateria')"><polyline :points="sparkline"/></svg>
      </div>
    </summary>
    <div class="device-settings">
      <small v-if="!device.offline && device.level!=='unknown' && device.level!=='wired' && readingSource(device)" class="muted">{{t('reading.from',{source:readingSource(device)})}}</small>
      <label class="field">{{t('ui.nombre_personalizado')}}<input maxlength="80" :value="options.alias" :placeholder="device.name" @change="$emit('option','alias',$event.target.value.trim())"/></label>
      <div class="device-actions" v-if="device.source!=='manual' || !historyUnavailable">
        <button type="button" class="device-action-button card-history-button" :disabled="Boolean(historyUnavailable)"
          :aria-describedby="historyUnavailable?'history-unavailable-'+device.id:undefined" @click="$emit('open-history')">
          <HistoryIcon :size="15" aria-hidden="true"/> {{t('ui.ver_historial')}}
          <ChevronRight v-if="!historyUnavailable" class="card-history-arrow" :size="15" aria-hidden="true"/>
        </button>
        <small v-if="historyUnavailable" :id="'history-unavailable-'+device.id">{{historyUnavailable}}</small>
      </div>
      <button type="button" class="device-action-button card-history-button" @click="$emit('open-health')">
        <Activity :size="15" aria-hidden="true"/> {{t('ui.salud_de_bateria')}}
        <ChevronRight class="card-history-arrow" :size="15" aria-hidden="true"/>
      </button>
      <template v-if="manualReading">
        <label class="field">{{t('battery.source')}}
          <select :value="manualReading.mode ?? 'fallback'" @change="$emit('battery-mode',$event.target.value)">
            <option value="fallback">{{t('battery.fallback')}}</option>
            <option value="automatic">{{t('battery.automatic')}}</option>
            <option value="manual">{{t('battery.manual')}}</option>
          </select>
        </label>
        <label class="field">{{t('battery.manual_level')}}
          <input type="number" min="0" max="100" :value="manualReading.percent" :aria-valuetext="manualReading.percent+' %'" @change="$emit('manual-level',$event)"/>
        </label>
      </template>
      <div v-if="manualOrder" class="actions">
        <button class="button" :disabled="!canMoveUp" @click="$emit('move',-1)">{{t('ui.subir')}}</button>
        <button class="button" :disabled="!canMoveDown" @click="$emit('move',1)">{{t('ui.bajar')}}</button>
      </div>
      <label v-if="historyEnabled && notifyStale" class="field">{{t('ui.aviso_de_lectura_antigua')}}
        <select :value="options.stale_days ?? ''" @change="$emit('option','stale_days',$event.target.value===''?null:Number($event.target.value))">
          <option value="">{{t('ui.general')}}</option><option value="0">{{t('ui.desactivado')}}</option>
          <option v-for="days in 14" :key="days" :value="days">{{days}} d</option>
        </select>
      </label>
      <details v-if="canConfigure" class="advanced device-options">
        <summary>{{t('ui.mas_opciones')}} <ChevronDown :size="14"/></summary>
        <label class="field">{{t('ui.aviso_de_bateria_baja')}}
          <select v-if="device.level?.tier!==undefined" :value="options.threshold ?? ''" @change="$emit('threshold',$event.target.value)"><option value="">{{t('ui.general')}}</option><option v-for="(title,i) in labels" :key="title" :value="i">{{title}}</option></select>
          <input v-else type="number" min="0" max="100" :placeholder="t('ui.general')" :value="options.threshold" :aria-valuetext="options.threshold==null?t('ui.general'):options.threshold+' %'" @change="$emit('threshold',$event.target.value)"/>
        </label>
        <button type="button" class="button hide-device" @click="$emit('option','hidden',true)">{{t('ui.ocultar_dispositivo')}}</button>
      </details>
      <button v-else type="button" class="button hide-device" @click="$emit('option','hidden',true)">{{t('ui.ocultar_dispositivo')}}</button>
    </div>
  </details>
</template>
