<script setup>
import {t,plural} from './i18n.js'
import {invoke} from '@tauri-apps/api/core'
import {computed,shallowRef,watch} from 'vue'
import {Plus,RefreshCw} from 'lucide-vue-next'
import DeviceCard from './DeviceCard.vue'

const props=defineProps({monitorMic:Boolean,shownDevices:Array,settings:Object,overlayReadable:Array,readingAges:Object,
  cardHistory:Object,loadingCardHistory:Boolean,searching:Boolean,ready:Boolean,prefs:Function,deviceOption:Function})
defineEmits(['refresh','discover','open-history','open-health','manual-level','battery-mode'])

const muted=shallowRef([])
const headsets=computed(()=>props.monitorMic ? props.shownDevices
  .filter(d=>!d.offline && d.category==='headset' && d.source!=='manual' && d.level!=='unknown')
  .map(d=>d.id).join('\n') : '')
watch(headsets,(ids,_,onCleanup)=>{
  muted.value=[]
  if(!ids) return
  let stopped=false,timer
  onCleanup(()=>{stopped=true;clearTimeout(timer)})
  async function refresh(){
    const result=await invoke('muted_headsets').catch(()=>[])
    if(stopped) return
    muted.value=result
    timer=setTimeout(refresh,4000)
  }
  void refresh()
},{immediate:true})

const deviceGroups=computed(()=>[
  {id:'active',title:t('ui.activos'),devices:props.shownDevices.filter(device=>!device.offline)},
  {id:'offline',title:t('ui.desconectados'),devices:props.shownDevices.filter(device=>device.offline)},
].filter(group=>group.devices.length))
const disconnectedCount=computed(()=>props.shownDevices.filter(device=>device.offline).length)

function historyUnavailable(id){
  if(!props.settings.history) return t('ui.el_registro_de_lecturas_esta_desactivado')
  if(!props.cardHistory?.last_readings) return props.loadingCardHistory?t('ui.consultando_lecturas_guardadas'):t('ui.el_historial_local_no_esta_disponible')
  return Object.hasOwn(props.cardHistory.last_readings,id)?'':t('ui.todavia_no_hay_lecturas_guardadas')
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
    <h1>{{t('ui.dispositivos')}}</h1>
    <button type="button" class="device-action-button reading-refresh" :disabled="!ready || searching" @click="$emit('refresh')"><RefreshCw :size="15" :class="{spinning:searching}"/><span role="status">{{searching?t('ui.actualizando'):t('ui.actualizar_lecturas')}}</span></button>
    <p v-if="shownDevices.length" class="devices-count">{{plural('device.monitored',shownDevices.length)}}<template v-if="disconnectedCount"> · {{plural('device.disconnected',disconnectedCount)}}</template></p>
    <dl class="reading-cadence" :aria-label="t('ui.intervalo_de_consulta')">
      <div><dt>{{t('ui.dispositivos')}}</dt><dd>{{t('ui.cada')}} {{settings.poll_devices_secs}} s</dd></div>
      <div><dt><span class="reading-cadence-separator" aria-hidden="true">·</span>{{t('ui.mandos_xinput')}}</dt><dd>{{t('ui.cada')}} {{settings.poll_secs}} s</dd></div>
    </dl>
  </header>

  <div v-if="!shownDevices.length" class="empty devices-empty">
    <h2>{{!ready?t('ui.cargando_dispositivos'):searching?t('ui.buscando_dispositivos'):t('ui.aun_no_hay_dispositivos')}}</h2>
    <div class="actions" v-if="ready && !searching">
      <button class="button" type="button" @click="$emit('discover')"><Plus :size="15"/> {{t('ui.anadir_dispositivo')}}</button>
    </div>
  </div>
  <section v-for="group in deviceGroups" :key="group.id" class="device-group" :class="{'offline-group':group.id==='offline'}" :aria-labelledby="'devices-'+group.id">
    <h2 :id="'devices-'+group.id" class="device-group-heading"><i aria-hidden="true"></i>{{group.title}}</h2>
    <div class="device-grid" :class="{'dense-grid':settings.compact_cards}">
      <DeviceCard v-for="(device,index) in group.devices" :key="device.id" :device="device" :mic-muted="muted.includes(device.id)" :options="prefs(device.id)"
        :reading-age="readingAges[device.id]" :chart="cardHistory?.charts?.[device.id]"
        :history-unavailable="historyUnavailable(device.id)" :history-enabled="settings.history" :notify-stale="settings.notify_stale"
        :manual-reading="settings.manual_devices[device.id]" :manual-order="settings.manual_order" :can-move-up="index>0" :can-move-down="index<group.devices.length-1"
        :can-configure="!device.offline && overlayReadable.includes(device.id)"
        @option="(key,value)=>deviceOption(device.id,key,value)" @open-history="$emit('open-history',device.id)" @open-health="$emit('open-health',device.id)"
        @manual-level="$emit('manual-level',device,$event)" @battery-mode="$emit('battery-mode',device.id,$event)" @move="orderDevice(device.id,group.devices[index+$event])"
        @threshold="setThreshold(device,$event)" @dragstart="draggedDevice=device.id" @dragend="draggedDevice=''"
        @dragover.prevent @drop.prevent="orderDevice(draggedDevice,device)"/>
    </div>
  </section>
</template>
