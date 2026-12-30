<script setup>
import {t,plural,regionalLocale} from './i18n.js'
import {computed} from 'vue'
import {Clock3,Monitor,Plus,RefreshCw} from 'lucide-vue-next'
import DeviceCard from './DeviceCard.vue'
import Segmented from './Segmented.vue'

const props=defineProps({mics:Object,shownDevices:Array,settings:Object,overlayReadable:Array,readingAges:Object,
  cardHistory:Object,loadingCardHistory:Boolean,searching:Boolean,ready:Boolean,prefs:Function,deviceOption:Function,
  pending:Number,linux:Boolean,canShowHud:Boolean,hudAvailable:Boolean,hudOpen:Boolean})
defineEmits(['refresh','discover','open-history','open-health','manual-level','battery-mode','show-hud'])

const groups=computed(()=>{
  const active=[],offline=[]
  for(const device of props.shownDevices){
    const group=device.offline?offline:active
    group.push(device)
  }
  return {active,offline}
})
const deviceGroups=computed(()=>[
  {id:'active',title:t('ui.activos'),devices:groups.value.active},
  {id:'offline',title:t('ui.desconectados'),devices:groups.value.offline},
].filter(group=>group.devices.length))
const pendingLabel=computed(()=>plural('redesign.pending',props.pending))
const hasCardSlot=computed(()=>!props.settings.compact_cards && groups.value.active.length%2===1)
const date=computed(()=>new Intl.DateTimeFormat(regionalLocale.value,{dateStyle:'medium'}))
const lastSeen=id=>props.cardHistory?.last_readings?.[id]?date.value.format(props.cardHistory.last_readings[id]*1000):''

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
    <div><h1>{{t('ui.dispositivos')}}</h1>
      <p v-if="shownDevices.length" class="devices-count">{{plural('device.monitored',shownDevices.length)}} · {{plural('redesign.active',groups.active.length)}} · {{plural('device.disconnected',groups.offline.length)}}</p>
    </div>
    <div class="heading-actions">
      <button v-if="canShowHud" type="button" :disabled="!hudAvailable && !hudOpen" :title="!hudAvailable && !hudOpen?t('ui.sin_lectura_reciente'):undefined" :aria-pressed="hudOpen" @click="$emit('show-hud')"><Monitor :size="15"/>{{t(hudOpen?'redesign.hide_hud':'redesign.show_hud')}}</button>
      <button type="button" class="primary device-action-button reading-refresh" :disabled="!ready || searching" @click="$emit('refresh')"><RefreshCw :size="15" :class="{spinning:searching}"/><span role="status">{{searching?t('ui.actualizando'):t('ui.actualizar_lecturas')}}</span></button>
    </div>
  </header>
  <div class="device-toolbar">
    <div class="device-options-bar">
      <div class="device-option-group">
        <span class="device-option-label">{{t('ui.orden')}}</span>
        <Segmented v-model="settings.manual_order" :label="t('ui.orden_de_los_dispositivos')" :options="[[false,t('ui.mas_urgentes')],[true,t('ui.mi_orden')]]"/>
      </div>
      <div class="device-option-group">
        <span class="device-option-label">{{t('ui.tarjetas')}}</span>
        <Segmented v-model="settings.compact_cards" :label="t('ui.tamano_de_las_tarjetas')" :options="[[false,t('ui.detalladas')],[true,t('ui.compactas')]]"/>
      </div>
    </div>
    <dl class="reading-cadence" :aria-label="t('ui.intervalo_de_consulta')">
      <Clock3 :size="14" aria-hidden="true"/>
      <div><dt>{{t('ui.dispositivos')}}</dt><dd>{{t('ui.cada')}} {{settings.poll_devices_secs}} s</dd></div>
      <div v-if="!linux"><dt><span class="reading-cadence-separator" aria-hidden="true">·</span>{{t('ui.mandos_xinput')}}</dt><dd>{{t('ui.cada')}} {{settings.poll_secs}} s</dd></div>
    </dl>
  </div>

  <div v-if="!shownDevices.length" class="empty devices-empty">
    <h2>{{pending?t('redesign.add_accessory'):!ready?t('ui.cargando_dispositivos'):searching?t('ui.buscando_dispositivos'):t('ui.aun_no_hay_dispositivos')}}</h2>
    <p v-if="pending">{{pendingLabel}}</p>
    <div class="actions" v-if="ready && !searching">
      <button class="button" type="button" @click="$emit('discover')"><Plus :size="15"/> {{t('ui.anadir_dispositivo')}}</button>
    </div>
  </div>
  <section v-for="group in deviceGroups" :key="group.id" class="device-group" :class="{'offline-group':group.id==='offline'}" :aria-labelledby="'devices-'+group.id">
    <div class="device-group-title">
      <h2 :id="'devices-'+group.id" class="device-group-heading"><i aria-hidden="true"></i>{{group.title}} <small>{{group.devices.length}}</small></h2>
      <button v-if="group.id==='active' && pending && !hasCardSlot" type="button" class="add-pending" @click="$emit('discover')">
        <Plus :size="14" aria-hidden="true"/>{{pendingLabel}}
      </button>
    </div>
    <div class="device-grid" :class="{'dense-grid':settings.compact_cards}">
      <DeviceCard v-for="(device,index) in group.devices" :key="device.id" :device="device" :mic-muted="device.offline ? null : mics?.[device.id] ?? null" :options="prefs(device.id)"
        :last-seen="lastSeen(device.id)" :reading-age="readingAges[device.id]" :chart="cardHistory?.charts?.[device.id]"
        :history-unavailable="historyUnavailable(device.id)" :history-enabled="settings.history" :notify-stale="settings.notify_stale"
        :manual-reading="settings.manual_devices[device.id]" :manual-order="settings.manual_order" :can-move-up="index>0" :can-move-down="index<group.devices.length-1"
        :can-configure="!device.offline && overlayReadable.includes(device.id)"
        @option="(key,value)=>deviceOption(device.id,key,value)" @open-history="$emit('open-history',device.id)" @open-health="$emit('open-health',device.id)"
        @manual-level="$emit('manual-level',device,$event)" @battery-mode="$emit('battery-mode',device.id,$event)" @move="orderDevice(device.id,group.devices[index+$event])"
        @threshold="setThreshold(device,$event)" @dragstart="draggedDevice=device.id" @dragend="draggedDevice=''"
        @dragover.prevent @drop.prevent="orderDevice(draggedDevice,device)"/>
      <button v-if="group.id==='active' && pending && hasCardSlot" class="device-add-card" type="button" @click="$emit('discover')">
        <span class="empty-icon"><Plus :size="20"/></span><strong>{{t('redesign.add_accessory')}}</strong><small>{{pendingLabel}}</small>
      </button>
    </div>
  </section>
</template>
