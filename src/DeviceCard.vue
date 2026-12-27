<script setup>
import {method,readingSource} from './readingSource.js'
import {t} from './i18n.js'
import {computed} from 'vue'
import {Activity,ChevronDown,ChevronRight,Clock3,History as HistoryIcon,Zap} from 'lucide-vue-next'
import MicStatus from './MicStatus.vue'
import DeviceIconPicker from './DeviceIconPicker.vue'
import {displayName,labels,levelText,tone} from './model.js'

const props=defineProps({
  micMuted:{type:Boolean,default:null},device:Object,options:Object,readingAge:String,lastSeen:String,chart:Object,historyUnavailable:String,
  historyEnabled:Boolean,manualOrder:Boolean,notifyStale:Boolean,canConfigure:Boolean,
  canMoveUp:Boolean,canMoveDown:Boolean,manualReading:Object,
})
defineEmits(['option','open-history','open-health','manual-level','battery-mode','move','threshold'])

const name=computed(()=>displayName(props.device,props.options))
const chargeWidth=computed(()=>{
  const level=props.device.level
  if(typeof level?.percent==='number') return level.percent
  if(typeof level?.tier==='number') return (level.tier+1)*25
  return 0
})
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
        <span class="device-identity"><strong>{{name}}</strong>
          <small v-if="method(device) || status || lastSeen && device.offline">{{method(device)}}<template v-if="status">{{method(device)?' · ':''}}<span class="device-battery-status">{{status}}</span></template><template v-if="lastSeen && device.offline">{{method(device)?' · ':''}}{{t('redesign.last_seen',{date:lastSeen})}}</template></small>
        </span>
        <span class="device-more" aria-hidden="true"><ChevronDown :size="16"/></span>
      </span>
      <div v-if="!device.offline" class="charge-reading">
        <span class="charge-value" :class="{'text-level':device.level?.percent===undefined}">
          <Zap v-if="device.charging" :size="14"/>{{device.level?.percent===undefined?levelText(device.level):device.level.percent+'%'}}
          <MicStatus :muted="micMuted" :show-unknown="device.source==='logitech_g733'"/>
        </span>
        <small v-if="device.charging">{{t('ui.cargando_2')}}</small>
        <small v-else-if="device.source==='manual'">{{t('ui.lectura_manual')}}</small>
        <small v-else-if="device.level==='unknown'">{{device.connection==='usb_receiver'?t('discover.receiver'):t('ui.sin_lectura_reciente')}}</small>
        <small v-else>{{readingAge}}</small>
      </div>
      <div v-if="device.level?.percent!==undefined || device.level?.tier!==undefined" class="charge-track" aria-hidden="true"><span :style="{width:chargeWidth+'%'}"></span></div>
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
          <input type="number" min="0" max="100" :value="manualReading.percent" @change="$emit('manual-level',$event)"/>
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
          <input v-else type="number" min="0" max="100" :placeholder="t('ui.general')" :value="options.threshold" @change="$emit('threshold',$event.target.value)"/>
        </label>
        <button type="button" class="button hide-device" @click="$emit('option','hidden',true)">{{t('ui.ocultar_dispositivo')}}</button>
      </details>
      <button v-else type="button" class="button hide-device" @click="$emit('option','hidden',true)">{{t('ui.ocultar_dispositivo')}}</button>
    </div>
  </details>
</template>
