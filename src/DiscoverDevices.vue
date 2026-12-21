<script setup>
import {computed} from 'vue'
import {invoke} from '@tauri-apps/api/core'
import {Bluetooth, Radar, RefreshCw} from 'lucide-vue-next'
import DeviceIcon from './DeviceIcon.vue'
import {t} from './i18n.js'
import {levelText} from './model.js'
import {discoveryGroups} from './discovery.js'

const props=defineProps({snapshot:Object,settings:Object,ready:Boolean,searching:Boolean,searched:Boolean,native:Boolean})
const emit=defineEmits(['search','add','review','history','bluetooth','error'])
const scenario=computed(()=>import.meta.env.DEV && props.snapshot.discovery_review ? {
  label:t('discover.review_label'),value:props.snapshot.discovery_scene,
  options:['mixed','empty','manual','automatic','zero','receiver','offline'].map(value=>[value,t('discover.review_'+value)]),
  select:async value=>{
    try{await invoke('action',{kind:'review_discovery',value})}
    catch(error){emit('error',error)}
  },
} : null)
const groups=computed(()=>discoveryGroups(props.snapshot,props.settings))
const nextGroups=computed(()=>[
  ['compatible',groups.value.compatible],['other',groups.value.other],
].filter(([,devices])=>devices.length))
const empty=computed(()=>props.ready && props.searched && !props.searching && !nextGroups.value.length)
const transport={
  bluetooth:'bluetooth',usb:'usb',usb_receiver:'usb_receiver',wired:'wired',wireless:'wireless',
}
const source={
  xinput:'xinput',ble:'ble',bluetooth_windows:'system',upower:'upower',windows_hid:'hid',
  hid:'hid',linux_hid:'hid',calibrated_hid:'hid',logitech_g733:'logitech',manual:'manual',
}
function method(device){
  const hardware=transport[device.connection]
  const api=source[device.source]
  return [hardware && !(hardware==='bluetooth' && api==='ble')?t('discover.method.'+hardware):'',
    api?t('discover.method.'+api):''].filter(Boolean).join(' · ')
}
function deviceName(device){
  const alias=props.settings.devices[device.id]?.alias
  if(alias) return alias
  const slot=/^xinput:([0-3])$/.exec(device.id)
  return slot?t('discover.xinput_slot',{slot:Number(slot[1])+1}):device.name
}
function icon(device){return {...device,icon:props.settings.devices[device.id]?.icon}}
function status(device){
  if(device.hidden) return t('discover.hidden')
  if(device.status==='battery') return device.source==='manual'
    ? t('discover.manual_battery',{level:levelText(device.level)})
    : t('discover.battery',{level:levelText(device.level)})
  return t('discover.'+device.status)
}
</script>

<template>
  <header class="view-heading">
    <div><h1>{{t('ui.anadir_dispositivo')}}</h1><p>{{t('discover.intro')}}</p></div>
    <button v-if="!empty" class="primary discovery-search" :disabled="!ready || searching" @click="$emit('search')">
      <RefreshCw :size="14" :class="{spinning:searching}" aria-hidden="true"/>
      {{t(searching?'ui.buscando_dispositivos':searched?'ui.volver_a_buscar':'discover.search')}}
    </button>
  </header>
  <section class="discover" :aria-label="t('ui.dispositivos_encontrados')" :aria-busy="searching">
    <label v-if="scenario" class="field scenario-select">
      {{scenario.label}}
      <select :value="scenario.value" :disabled="searching" @change="scenario.select($event.target.value)">
        <option v-for="[value,label] in scenario.options" :key="value" :value="value">{{label}}</option>
      </select>
    </label>
    <p v-if="searching" role="status" class="muted">{{t('discover.searching_detail')}}</p>
    <div v-if="empty" class="empty card">
      <span class="empty-icon"><Radar :size="29" aria-hidden="true"/></span>
      <h2>{{t('discover.empty')}}</h2>
      <p>{{t('discover.power')}}</p>
      <button class="primary" @click="$emit('search')"><RefreshCw :size="14" aria-hidden="true"/> {{t('ui.volver_a_buscar')}}</button>
      <details class="connect-help">
        <summary>{{t('discover.help')}}</summary>
        <ul><li>{{t('discover.help_bluetooth')}}</li><li>{{t('discover.help_receiver')}}</li><li>{{t('discover.help_sleep')}}</li></ul>
        <button v-if="native && settings.bluetooth && snapshot.diagnostic?.platform==='windows'" @click="$emit('bluetooth')">
          <Bluetooth :size="14" aria-hidden="true"/> {{t('ui.abrir_bluetooth_de_windows')}}
        </button>
      </details>
    </div>
    <template v-for="[kind,devices] of nextGroups" :key="kind">
      <h2 class="group-label">{{t('discover.group.'+kind)}}</h2>
      <div v-for="device in devices" :key="device.id" class="discover-row card">
        <DeviceIcon :row="icon(device)" :size="20"/>
        <div>
          <div class="discover-title"><strong>{{deviceName(device)}}</strong></div>
          <small v-if="method(device)">{{method(device)}}</small>
          <small>{{status(device)}}</small>
        </div>
        <button v-if="device.hidden" class="primary" :disabled="searching" @click="$emit('add',device)">{{t('discover.show')}}</button>
        <button v-else-if="kind==='compatible'" class="primary" :disabled="searching" @click="$emit('add',device)">{{t('ui.anadir')}}</button>
        <button v-else class="primary" :disabled="searching" @click="$emit('review',device)">{{t(device.calibration?'ui.configurar':'discover.inspect')}}</button>
      </div>
    </template>
    <details v-if="groups.registered.length" class="settings-details discovery-registered">
      <summary>{{t('discover.registered')}}</summary>
      <div v-for="device in groups.registered" :key="device.id" class="discover-row card">
        <DeviceIcon :row="icon(device)" :size="20"/>
        <div><strong>{{deviceName(device)}}</strong><small v-if="method(device)">{{method(device)}}</small><small>{{status(device)}}</small></div>
        <button v-if="device.hidden" :disabled="searching" @click="$emit('add',device)">{{t('discover.show')}}</button>
        <button v-else-if="device.known && snapshot.diagnostic?.sqlite" :disabled="searching"
          @click="$emit('history',device.id)">{{t('ui.abrir_historial')}}</button>
      </div>
    </details>
  </section>
</template>
