<script setup>
import {computed} from 'vue'
import {Plus,RefreshCw} from 'lucide-vue-next'
import DeviceCard from './DeviceCard.vue'

const props=defineProps({shownDevices:Array,settings:Object,overlayReadable:Array,readingAges:Object,
  cardHistory:Object,loadingCardHistory:Boolean,searching:Boolean,ready:Boolean,prefs:Function,deviceOption:Function})
defineEmits(['refresh','discover','open-history','open-health','manual-level'])

const deviceGroups=computed(()=>[
  {id:'active',title:'Activos',devices:props.shownDevices.filter(device=>!device.offline)},
  {id:'offline',title:'Desconectados',devices:props.shownDevices.filter(device=>device.offline)},
].filter(group=>group.devices.length))
const disconnectedCount=computed(()=>props.shownDevices.filter(device=>device.offline).length)

function historyUnavailable(id){
  if(!props.settings.history) return 'El registro de lecturas está desactivado.'
  if(!props.cardHistory?.last_readings) return props.loadingCardHistory?'Consultando lecturas guardadas…':'El historial local no está disponible.'
  return Object.hasOwn(props.cardHistory.last_readings,id)?'':'Todavía no hay lecturas guardadas.'
}

let draggedDevice=''
function orderDevice(id,target){
  if(!target) return
  const devices=props.shownDevices
  const source=devices.find(device=>device.id===id)
  if(!source || Boolean(source.offline)!==Boolean(target.offline)) return
  const ids=devices.map(device=>device.id)
  const from=ids.indexOf(id)
  const index=ids.indexOf(target.id)
  if(index<0 || from===index) return
  ids.splice(from,1)
  ids.splice(index,0,id)
  props.settings.device_order=[...ids,...props.settings.device_order.filter(id=>!ids.includes(id))].slice(0,256)
}
function setThreshold(device,text){
  const max=device.level?.tier!==undefined?3:100
  props.deviceOption(device.id,'threshold',text===''?null:Math.min(max,Math.max(0,Math.round(Number(text)||0))))
}
</script>

<template>
  <header class="view-heading devices-heading">
    <h1>Dispositivos</h1>
    <button type="button" class="device-action-button reading-refresh" :disabled="!ready || searching" @click="$emit('refresh')"><RefreshCw :size="15" :class="{spinning:searching}"/><span role="status">{{searching?'Actualizando…':'Actualizar lecturas'}}</span></button>
    <p v-if="shownDevices.length" class="devices-count">{{shownDevices.length === 1 ? '1 dispositivo en seguimiento' : shownDevices.length+' dispositivos en seguimiento'}}<template v-if="disconnectedCount"> · {{disconnectedCount}} {{disconnectedCount===1?'desconectado':'desconectados'}}</template></p>
    <dl class="reading-cadence" aria-label="Intervalo de consulta">
      <div><dt>Dispositivos</dt><dd>cada {{settings.poll_devices_secs}} s</dd></div>
      <div><dt><span class="reading-cadence-separator" aria-hidden="true">·</span>Mandos XInput</dt><dd>cada {{settings.poll_secs}} s</dd></div>
    </dl>
  </header>

  <div v-if="!shownDevices.length" class="empty devices-empty">
    <h2>{{!ready?'Cargando dispositivos…':searching?'Buscando dispositivos…':'Aún no hay dispositivos'}}</h2>
    <div class="actions" v-if="ready && !searching">
      <button class="button" type="button" @click="$emit('discover')"><Plus :size="15"/> Añadir dispositivo</button>
    </div>
  </div>
  <section v-for="group in deviceGroups" :key="group.id" class="device-group" :class="{'offline-group':group.id==='offline'}" :aria-labelledby="'devices-'+group.id">
    <h2 :id="'devices-'+group.id" class="device-group-heading"><i aria-hidden="true"></i>{{group.title}}</h2>
    <div class="device-grid" :class="{'dense-grid':settings.compact_cards}">
      <DeviceCard v-for="(device,index) in group.devices" :key="device.id" :device="device" :options="prefs(device.id)"
        :reading-age="readingAges[device.id]" :chart="cardHistory?.charts?.[device.id]"
        :history-unavailable="historyUnavailable(device.id)" :history-enabled="settings.history" :notify-stale="settings.notify_stale"
        :manual-order="settings.manual_order" :can-move-up="index>0" :can-move-down="index<group.devices.length-1"
        :can-configure="!device.offline && overlayReadable.includes(device.id)"
        @option="(key,value)=>deviceOption(device.id,key,value)" @open-history="$emit('open-history',device.id)" @open-health="$emit('open-health',device.id)"
        @manual-level="$emit('manual-level',device,$event)" @move="orderDevice(device.id,group.devices[index+$event])"
        @threshold="setThreshold(device,$event)" @dragstart="draggedDevice=device.id" @dragend="draggedDevice=''"
        @dragover.prevent @drop.prevent="orderDevice(draggedDevice,device)"/>
    </div>
  </section>
</template>
