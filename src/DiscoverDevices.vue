<script setup>
import {computed,ref,watch} from 'vue'
import {invoke} from '@tauri-apps/api/core'
import {Bluetooth, Radar, RefreshCw, Search} from 'lucide-vue-next'
import DeviceIcon from './DeviceIcon.vue'
import {t} from './i18n.js'
import {kinds,levelText} from './model.js'
import Segmented from './Segmented.vue'
import {method} from './readingSource.js'
import {matchesDiscovery,transportGroup} from './discovery.js'

const props=defineProps({snapshot:Object,settings:Object,ready:Boolean,searching:Boolean,searched:Boolean,native:Boolean,groups:{type:Object,required:true}})
const emit=defineEmits(['search','add','add-all','review','history','bluetooth','error'])
const scenario=computed(()=>import.meta.env.DEV && props.snapshot.discovery_review ? {
  label:t('discover.review_label'),value:props.snapshot.discovery_scene,
  options:['mixed','empty','manual','automatic','zero','receiver','offline'].map(value=>[value,t('discover.review_'+value)]),
  select:async value=>{
    try{await invoke('action',{kind:'review_discovery',value})}
    catch(error){emit('error',error)}
  },
} : null)
const filter=ref('all'), query=ref('')
const rawGroups=computed(()=>{
  const {compatible,other,registered}=props.groups
  return [
    ['compatible',compatible.filter(d=>!d.hidden)],
    ['configuration',other.filter(d=>d.calibration && !d.hidden && d.level!=='wired')],
    ['other',other.filter(d=>(!d.calibration || d.level==='wired') && !d.hidden)],
    ['hidden',[...compatible,...other,...registered].filter(d=>d.hidden)],
    ['registered',registered.filter(d=>!d.hidden)],
  ]
})
const filterOptions=computed(()=>{
  const available=new Set(rawGroups.value.flatMap(([,rows])=>rows.map(transportGroup)))
  return ['all','usb','bluetooth','xinput','other'].filter(id=>id==='all' || available.has(id) && (id!=='xinput' || props.snapshot.diagnostic?.platform!=='linux'))
    .map(id=>[id,t('redesign.filter.'+id)])
})
watch(filterOptions,options=>{if(!options.some(([id])=>id===filter.value))filter.value='all'})
const visibleGroups=computed(()=>rawGroups.value.map(([id,rows])=>[id,rows.filter(d=>{
  const q=query.value.trim()
  return matchesDiscovery(d,filter.value,q,q ? [deviceName(d),method(d),kinds.value[d.category]] : [])
})]).filter(([,rows])=>rows.length))
const addableVisible=computed(()=>{
  const q=query.value.trim()
  return props.groups.addable.filter(d=>matchesDiscovery(d,filter.value,q,q ? [deviceName(d),method(d),kinds.value[d.category]] : []))
})
const empty=computed(()=>props.ready && props.searched && !props.searching && !rawGroups.value.slice(0,4).some(([,rows])=>rows.length))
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
    <div v-if="rawGroups.some(([,rows])=>rows.length)" class="discovery-toolbar">
      <label class="discovery-input search-field"><Search :size="16" aria-hidden="true"/><input v-model="query" type="search" :aria-label="t('redesign.discovery_search')" :placeholder="t('redesign.discovery_search')"/></label>
      <Segmented v-if="filterOptions.length>1" v-model="filter" :label="t('redesign.connection_filter')" :options="filterOptions"/>
    </div>
    <p v-if="searching" role="status" class="muted">{{t('discover.searching_detail')}}</p>
    <p v-else-if="!visibleGroups.length && (query.trim() || filter!=='all')" role="status">{{t('redesign.discovery_no_matches')}}</p>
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
    <section v-for="[kind,devices] of visibleGroups" :key="kind" class="discover-category" :aria-labelledby="'found-'+kind">
      <div class="discover-heading">
        <h2 :id="'found-'+kind" class="group-label">{{t(kind==='registered'?'discover.registered':'discover.group.'+kind)}} <small>{{devices.length}}</small></h2>
        <button v-if="kind==='compatible' && addableVisible.length>1" :disabled="!ready || searching"
          @click="$emit('add-all',addableVisible)">{{t('discover.add_all',{count:addableVisible.length})}}</button>
      </div>
      <div class="card discover-list" :class="{'discovery-registered':kind==='registered'}">
      <div v-for="device in devices" :key="device.id" class="discover-row">
        <span class="found-device-icon"><DeviceIcon :row="icon(device)" :size="19"/></span>
        <div>
          <div class="discover-title"><strong>{{deviceName(device)}}</strong></div>
          <small v-if="method(device)">{{method(device)}}</small>
          <small>{{status(device)}}</small>
        </div>
        <button v-if="device.hidden" class="primary" :disabled="searching" @click="$emit('add',device)">{{t('discover.show')}}</button>
        <button v-else-if="kind==='registered' && device.known && snapshot.diagnostic?.sqlite" :disabled="searching" @click="$emit('history',device.id)">{{t('ui.abrir_historial')}}</button>
        <button v-else-if="kind==='compatible'" class="primary" :disabled="searching" @click="$emit('add',device)">{{t('ui.anadir')}}</button>
        <button v-else-if="kind!=='registered' && device.level!=='wired'" :class="{primary:device.calibration}" :disabled="searching" @click="$emit('review',device)">{{t(device.calibration?'ui.configurar':'discover.inspect')}}</button>
      </div>
      </div>
    </section>
  </section>
</template>