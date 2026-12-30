<script setup>
import {t} from './i18n.js'
import {computed,onUnmounted,ref,shallowRef,watch} from 'vue'
import {invoke} from '@tauri-apps/api/core'
import {Info,RefreshCw} from 'lucide-vue-next'
import BatteryHealthCard from './BatteryHealthCard.vue'
import './battery-health.css'

const props=defineProps({native:Boolean,visible:Boolean,device:String,navigationRequest:{type:Number,default:0},prefs:Function,revision:Number,powerRevision:Number,readings:String})
const emit=defineEmits(['option'])
const view=shallowRef(null), loading=ref(false), error=ref(''), today=ref(new Date())
const peripherals=computed(()=>[...(view.value?.peripherals??[])].sort((a,b)=>Number(b.id===props.device)-Number(a.id===props.device)))
let request=0, timer, queued=false

async function reload(reset=false){
  if(!props.native || !props.visible) return
  if(loading.value && !reset){queued=true;return}
  queued=false
  if(reset) view.value=null
  const id=++request
  loading.value=true
  error.value=''
  today.value=new Date()
  try {
    const result=await invoke('battery_health')
    if(id===request) view.value=result
  } catch (cause) {
    if(id===request) error.value=String(cause?.message || cause)
  } finally {
    if(id===request){
      loading.value=false
      if(queued) void reload()
    }
  }
}

watch(()=>props.visible,(visible)=>{
  request++
  queued=false
  loading.value=false
  clearInterval(timer)
  if(visible && props.native){
    today.value=new Date()
    void reload(true)
    timer=setInterval(reload,60000)
  }
},{immediate:true})
watch([()=>props.revision,()=>props.powerRevision,()=>props.readings],()=>{void reload()})
onUnmounted(()=>{request++;clearInterval(timer)})
</script>

<template>
  <header class="view-heading health-heading">
    <div><h1>{{t('ui.salud_de_bateria')}}</h1><p>{{t('ui.capacidad_de_tu_equipo_y_autonomia_observada_de_tus_perifericos')}}</p></div>
    <button v-if="native" type="button" :aria-label="t('ui.actualizar_salud_de_bateria')" :title="t('ui.actualizar')" :disabled="loading" @click="reload()">
      <RefreshCw :size="16" aria-hidden="true"/>{{t('redesign.recalculate')}}
    </button>
  </header>
  <p v-if="!native" class="feedback">{{t('ui.abre_radar_de_bateria_para_consultar_estas_lecturas')}}</p>
  <p v-else-if="error" class="feedback error" role="alert">{{error}}</p>
  <p v-else-if="!view && loading" class="muted" role="status">{{t('ui.consultando_baterias')}}</p>
  <div v-if="view" :aria-busy="loading" :class="{'health-pair':view.peripherals.length===1 && view.batteries.length===1}">
    <p v-if="view.peripherals.length" class="health-explainer"><Info :size="17" aria-hidden="true"/>{{t('redesign.health_explainer')}}</p>
    <p v-if="view.incomplete" class="feedback" role="status">{{t('ui.el_sistema_no_pudo_completar_la_lectura_de_todas_las_baterias_internas')}}</p>
    <p v-if="!view.history_available" class="feedback" role="status">{{t('ui.el_historial_de_autonomia_no_esta_disponible')}}</p>
    <p v-else-if="!view.history_enabled && view.peripherals.length" class="feedback" role="status">{{t('ui.activa_el_registro_de_lecturas_en_ajustes_para_recopilar_nuevas_sesiones')}}</p>
    <section v-if="view.peripherals.length" class="health-group" aria-labelledby="health-peripherals">
      <h2 id="health-peripherals">{{t('ui.perifericos')}} <small>{{view.peripherals.length}}</small></h2>
      <div class="health-grid">
        <BatteryHealthCard v-for="(entry,index) in peripherals"
          :key="entry.id" :entry="entry" :name="prefs(entry.id).alias || entry.name" :initially-open="device?entry.id===device:index<2" :open-request="entry.id===device?navigationRequest:0"
          :today="today" :options="prefs(entry.id).battery" @metadata="emit('option',entry.id,'battery',$event)"/>
      </div>
    </section>
    <section v-if="view.batteries.length" class="health-group" aria-labelledby="health-internal">
      <h2 id="health-internal">{{t('ui.baterias_internas')}}</h2>
      <p v-if="view.system_charge != null" class="muted">{{t('ui.carga_del_sistema')}} {{view.system_charge}} %</p>
      <div class="health-grid">
        <BatteryHealthCard v-for="(battery,index) in view.batteries" :key="battery.id" :entry="battery" :initially-open="battery.id===device" :open-request="battery.id===device?navigationRequest:0" internal
          :name="view.batteries.length===1 ? t('ui.bateria_principal') : t('health.battery_number',{count:index+1})"
          :today="today" :options="prefs(battery.id).battery" @metadata="emit('option',battery.id,'battery',$event)"/>
      </div>
    </section>
    <div v-if="!view.batteries.length && !view.peripherals.length && !view.incomplete" class="empty">
      <h2>{{t('ui.aun_no_hay_baterias_en_seguimiento')}}</h2>
      <p>{{t('ui.usa_anadir_dispositivo_para_seguir_un_periferico_compatible')}}</p>
    </div>
  </div>
</template>