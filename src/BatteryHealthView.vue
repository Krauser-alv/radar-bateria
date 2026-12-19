<script setup>
import {onUnmounted,ref,watch} from 'vue'
import {invoke} from '@tauri-apps/api/core'
import {RefreshCw} from 'lucide-vue-next'
import BatteryHealthCard from './BatteryHealthCard.vue'
import Segmented from './Segmented.vue'
import './battery-health.css'

const props=defineProps({native:Boolean,visible:Boolean,examples:Boolean,device:String,prefs:Function,revision:Number,powerRevision:Number})
const emit=defineEmits(['examples','option'])
const showExamples=import.meta.env.DEV
const view=ref(null), loading=ref(false), error=ref('')
let request=0, timer, queued=false

async function reload(reset=false){
  if(!props.native || !props.visible) return
  if(loading.value && !reset){queued=true;return}
  queued=false
  if(reset) view.value=null
  const id=++request
  loading.value=true
  error.value=''
  try {
    const result=await invoke('battery_health',{examples:props.examples})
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

watch([()=>props.examples,()=>props.visible],([,visible])=>{
  request++
  queued=false
  loading.value=false
  clearInterval(timer)
  if(visible && props.native){
    void reload(true)
    timer=setInterval(reload,60000)
  }
},{immediate:true})
watch([()=>props.revision,()=>props.powerRevision],()=>{if(!props.examples) void reload()})
onUnmounted(()=>{request++;clearInterval(timer)})
</script>

<template>
  <header class="view-heading health-heading">
    <div><h1>Salud de batería</h1><p>Capacidad de tu equipo y autonomía observada de tus periféricos.</p></div>
    <button v-if="native" type="button" aria-label="Actualizar salud de batería" title="Actualizar" :disabled="loading" @click="reload()">
      <RefreshCw :size="16" aria-hidden="true"/>
    </button>
  </header>
  <div v-if="native && showExamples" class="health-toolbar">
    <Segmented :options="[[false,'Mis dispositivos'],[true,'Ejemplos simulados']]" :model-value="examples"
      label="Origen de las lecturas" @update:model-value="emit('examples',$event)"/>
    <span v-if="examples" class="muted">Datos de demostración</span>
  </div>
  <p v-if="!native" class="feedback">Abre Radar de Batería para consultar estas lecturas.</p>
  <p v-else-if="error" class="feedback error" role="alert">{{error}}</p>
  <p v-else-if="!view && loading" class="muted" role="status">Consultando baterías…</p>
  <div v-if="view" :aria-busy="loading">
    <p v-if="view.incomplete" class="feedback" role="status">El sistema no pudo completar la lectura de todas las baterías internas.</p>
    <p v-if="!view.history_available" class="feedback" role="status">El historial de autonomía no está disponible.</p>
    <p v-else-if="!view.history_enabled && view.peripherals.length" class="feedback" role="status">Activa el registro de lecturas en Ajustes para recopilar nuevas sesiones.</p>
    <section v-if="view.batteries.length" class="health-group" aria-labelledby="health-internal">
      <h2 id="health-internal">Baterías internas</h2>
      <p v-if="view.system_charge != null" class="muted">Carga del sistema · {{view.system_charge}} %</p>
      <div class="health-grid">
        <BatteryHealthCard v-for="(battery,index) in view.batteries" :key="battery.id" :entry="battery" :initially-open="battery.id===device" internal
          :name="examples ? ['Batería en buen estado','Batería con desgaste'][index] : view.batteries.length===1 ? 'Batería principal' : 'Batería '+(index+1)"
          :editable="!examples" :options="prefs(battery.id).battery" @metadata="emit('option',battery.id,'battery',$event)"/>
      </div>
    </section>
    <section v-if="view.peripherals.length" class="health-group" aria-labelledby="health-peripherals">
      <h2 id="health-peripherals">Periféricos</h2>
      <div class="health-grid">
        <BatteryHealthCard v-for="entry in [...view.peripherals].sort((a,b)=>Number(b.id===device)-Number(a.id===device))"
          :key="entry.id" :entry="entry" :name="prefs(entry.id).alias || entry.name" :initially-open="entry.id===device"
          :editable="!examples" :options="prefs(entry.id).battery" @metadata="emit('option',entry.id,'battery',$event)"/>
      </div>
    </section>
    <div v-if="!view.batteries.length && !view.peripherals.length && !view.incomplete" class="empty">
      <h2>Aún no hay baterías en seguimiento</h2>
      <p>Usa «Añadir dispositivo» para seguir un periférico compatible.</p>
    </div>
  </div>
</template>
