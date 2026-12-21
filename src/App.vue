<script setup>
import {t,language,plural,setLanguage} from './i18n.js'
import {computed,defineAsyncComponent,onMounted,onUnmounted,ref,shallowRef,watch} from 'vue'
import {invoke,isTauri} from '@tauri-apps/api/core'
import {getCurrentWebviewWindow} from '@tauri-apps/api/webviewWindow'
import {ArrowLeft,Activity,BatteryLow,BatteryMedium,Bluetooth,Plus,RefreshCw,Settings2,X} from 'lucide-vue-next'
import DeviceIcon from './DeviceIcon.vue'
import DevicesView from './DevicesView.vue'
import WindowBar from './WindowBar.vue'
import {clone,defaults,levelText,selected,sources} from './model.js'
import {usePreferences} from './usePreferences.js'

const BatteryHealthView=defineAsyncComponent(()=>import('./BatteryHealthView.vue'))
const History=defineAsyncComponent(()=>import('./History.vue'))
const SettingsView=defineAsyncComponent(()=>import('./SettingsView.vue'))
const SetupCalibration=defineAsyncComponent(()=>import('./SetupCalibration.vue'))
const native=isTauri()
const nav=computed(()=>[['devices',t('ui.dispositivos'),BatteryMedium],['discover',t('ui.anadir_dispositivo'),Plus],['health',t('ui.salud_de_bateria'),Activity],['settings',t('ui.ajustes'),Settings2]])
const page=ref('devices')
const settings=ref(defaults())
const snapshot=shallowRef({devices:[],known_devices:[],inventory:[],overlay_devices:[],overlay_readable:[],rows:[],screens:[],demo:0,notices:[],searching:false,search_completed:0})
watch([()=>settings.value.language,()=>snapshot.value.system_language],([preference,system])=>setLanguage(preference,system??navigator.language),{immediate:true,flush:'sync'})
const ready=ref(!native),error=ref(''),notice=ref(''),searchPending=ref(false)
const placementKey=ref('group'),historyRevision=ref(0),shortcutDraft=ref(settings.value.shortcut)
const cardHistory=shallowRef(null), readingAges=ref({}), setup=ref(null), diagnostic=ref(false)
const historyDevice=ref(''),historyDays=ref(30),loadingCardHistory=ref(false)
const batteryToast=ref(null)
const healthDevice=ref('')
let initialSnapshot=true
const closing=ref(false)
const documentVisible=ref(!document.hidden), minimized=ref(false)
const panelVisible=computed(()=>documentVisible.value && !minimized.value)
let syncSequence=0,minuteTimer,clockTimer,toastTimer
const listeners=[]
let cardHistoryRequest=0, cardHistoryPending=false, cardHistoryQueued=false, mounted=false
const defaultOptions={alias:'',icon:'',threshold:null,hidden:false}
const secondsNow=()=>Date.now()/1000
const profile=computed(()=>settings.value.profiles.find(p=>p.id===settings.value.active) ?? settings.value.profiles[0])
const receiverOnly=device=>device.source==='logitech_g733' && device.level==='unknown'
const tracked=id=>settings.value.tracked===null || settings.value.tracked.includes(id)
const shownDevices=computed(()=>{
  const score=d=>d.level?.percent ?? [5,35,65,100][d.level?.tier] ?? 101
  const rank=new Map(settings.value.device_order.map((id,index)=>[id,index]))
  const devices=new Map((snapshot.value.known_devices??[]).map(d=>[d.id,{...d,level:'unknown',offline:true}]))
  for(const device of snapshot.value.devices){
    devices.set(device.id,receiverOnly(device)?{...device,offline:true}:device)
  }
  for(const device of snapshot.value.internal_devices??[]) devices.set(device.id,device)
  return [...devices.values()].filter(d=>(d.category==='internal' || tracked(d.id)) && !settings.value.devices[d.id]?.hidden).sort((a,b)=>settings.value.manual_order
    ? (rank.get(a.id)??256)-(rank.get(b.id)??256) : Number(!!a.offline)-Number(!!b.offline) || score(a)-score(b))
})
const visibleReadings=computed(()=>page.value==='devices' && panelVisible.value
  ? shownDevices.value.filter(device=>!device.offline && !device.charging && device.source!=='manual')
  : [])
const showCardHistory=computed(()=>native && ready.value && panelVisible.value && page.value==='devices' &&
  settings.value.history && shownDevices.value.some(device=>device.source!=='manual'))
const selectableDevices=computed(()=>{
  const ids=new Set(snapshot.value.overlay_devices)
  return snapshot.value.devices.filter(d=>ids.has(d.id) && !prefs(d.id).hidden)
})
const foundDevices=computed(()=>{
  const live=snapshot.value.devices
  const names=new Set(live.map(d=>d.name.toLowerCase()))
  return [
    ...live.filter(d=>!tracked(d.id)||prefs(d.id).hidden).map(d=>({...d,supported:true})),
    ...snapshot.value.inventory.filter(d=>!names.has(d.name.toLowerCase())&&!tracked(d.id)),
  ]
})
const searching=computed(()=>searchPending.value || snapshot.value.searching)
function report(e){error.value=String(e?.message || e)}
function closeBatteryToast(){clearTimeout(toastTimer);batteryToast.value=null}
function showBatteryToast(alert){
  clearTimeout(toastTimer)
  batteryToast.value=alert
  toastTimer=setTimeout(closeBatteryToast,8000)
}
const {assign,acceptSnapshot,save,saveIssue}=usePreferences({
  settings,ready,native,invoke,
  onAssigned:value=>{shortcutDraft.value=value.shortcut},
  afterSave:()=>{if(!closing.value) void sync().catch(report)},
})

async function sync(){
  if(!native) return
  const sequence=++syncSequence
  const result=await invoke('snapshot')
  if(sequence!==syncSequence) return
  const searchCompleted=result.search_completed>snapshot.value.search_completed
  const cardsWereVisible=showCardHistory.value
  snapshot.value=result
  if(initialSnapshot && result.health_review){
    page.value='health'
  }
  initialSnapshot=false
  if(searchCompleted){
    historyRevision.value++
    if(cardsWereVisible) void refreshCards()
  }
  acceptSnapshot(result)
}
async function flushPanelExit(){
  if(closing.value) return
  document.activeElement?.blur()
  closing.value=true
  try {
    const saved=await save()
    await invoke('panel_lifecycle',{event:saved?'saved':'rejected'})
  }catch(error){report(error)}
  finally{closing.value=false}
}
watch(page,(next)=>{
  notice.value='';error.value='';setup.value=null
  document.querySelector('.workspace')?.scrollTo(0,0)
  if(next==='discover' && ready.value) void search(true)
})
watch([visibleReadings,language],updateReadingAges)
watch(panelVisible,visible=>{
  if(visible && native && ready.value) void sync().catch(report)
})
watch(showCardHistory,enabled=>{
  clearInterval(minuteTimer)
  if(enabled){
    void refreshCards()
    minuteTimer=setInterval(refreshCards,60000)
  }else{
    cardHistoryRequest++
    cardHistoryQueued=false
    loadingCardHistory.value=false
    if(!settings.value.history) cardHistory.value=null
  }
})
watch(()=>snapshot.value.low_battery_alert?.id,()=>{
  const alert=snapshot.value.low_battery_alert
  if(alert) showBatteryToast(alert)
})
onMounted(async()=>{
  mounted=true
  document.addEventListener('visibilitychange',onVisibilityChange)
  updateReadingAges()
  try {
    if(native){
      const legacy=localStorage.getItem('volt.options')
      if(legacy){
        try {await invoke('migrate',{legacy:JSON.parse(legacy)});localStorage.removeItem('volt.options')}
        catch(e){report(e)}
      }
      const panel=getCurrentWebviewWindow()
      for(const [event,listener] of [['volt-exit-request',flushPanelExit],['volt-change',()=>{if(panelVisible.value) void sync().catch(report)}]]){
        const stop=await panel.listen(event,listener)
        if(!mounted){stop();return}
        listeners.push(stop)
      }
      await invoke('panel_lifecycle',{event:'listening'})
      await sync()
    } else {
      const stored=localStorage.getItem('volt.browserPreview.v2')
      if(stored) {
        const previous=JSON.parse(stored)
        if(previous.version===3){
          if(previous.poll_secs===5) previous.poll_secs=30
          if(previous.poll_devices_secs===25) previous.poll_devices_secs=30
        }
        assign({...defaults(),...previous,version:4})
      }
    }
  }catch(e){report(e)}
  finally{if(mounted) ready.value=true}
})
onUnmounted(()=>{
  mounted=false
  cardHistoryRequest++
  cardHistoryQueued=false
  document.removeEventListener('visibilitychange',onVisibilityChange)

  clearInterval(minuteTimer)
  clearTimeout(clockTimer)
  clearTimeout(toastTimer)
  for(const stop of listeners) stop()
})

function onVisibilityChange(){
  documentVisible.value=!document.hidden
}

function updateReadingAges(){
  clearTimeout(clockTimer)
  const now=secondsNow()
  const labels=Object.create(null)
  let next=Infinity
  for(const device of visibleReadings.value){
    const seconds=Math.max(0,Math.floor(now-device.at))
    if(!Number.isFinite(seconds)) continue
    if(seconds<5){
      labels[device.id]=t('ui.actualizado_ahora')
      next=Math.min(next,device.at+5)
      continue
    }
    const [unit,duration]=seconds<60?['s',1]:seconds<3600?['min',60]:seconds<86400?['h',3600]:['d',86400]
    const count=Math.floor(seconds/duration)
    labels[device.id]=t('reading.updated_ago',{value:count,unit})
    next=Math.min(next,device.at+(count+1)*duration)
  }
  if(Object.keys(labels).length!==Object.keys(readingAges.value).length ||
    Object.keys(labels).some(id=>readingAges.value[id]!==labels[id])) readingAges.value=labels
  if(Number.isFinite(next)) clockTimer=setTimeout(updateReadingAges,Math.max(1,Math.ceil((next-now)*1000)))
}

async function action(kind,value=null){
  try {
    if(native){
      if(kind!=='quit' && !await save()) return
      await invoke('action',{kind,value})
      if(kind!=='quit') await sync()
    } else if(import.meta.env.DEV && kind==='demo') snapshot.value={...snapshot.value,demo:Number(value)}
    else if(kind==='edit' || kind==='stop_edit') snapshot.value={...snapshot.value,editing:kind==='edit'}
    else if(kind==='preview_low_battery') showBatteryToast({name:t('ui.dispositivo_de_prueba'),level:{percent:Math.min(profile.value.threshold,10)},preview:true})
    return true
  }catch(e){report(e)}
}
async function search(discover=false){
  if(searching.value) return
  searchPending.value=true
  error.value=''
  try {await action(discover?'discover':'refresh')}
  finally {searchPending.value=false}
}
function prefs(id){
  return settings.value.devices[id] ?? defaultOptions
}
function name(device){return prefs(device.id).alias||device.name}
function deviceOption(id,key,value){settings.value.devices[id]={...prefs(id),[key]:value}}
async function refreshCards(){
  if(!showCardHistory.value) return
  if(cardHistoryPending){cardHistoryQueued=true;return}
  cardHistoryPending=true
  const request=++cardHistoryRequest
  loadingCardHistory.value=true
  try {
    const histories=await invoke('card_history')
    if(request===cardHistoryRequest) cardHistory.value=histories
  } catch {
    if(request===cardHistoryRequest) cardHistory.value=null
  } finally {
    if(request===cardHistoryRequest) loadingCardHistory.value=false
    cardHistoryPending=false
    if(cardHistoryQueued){
      cardHistoryQueued=false
      void refreshCards()
    }
  }
}
function openHealth(id=''){
  healthDevice.value=id
  page.value='health'
}
function openHistory(id=''){
  historyDevice.value=id
  const last=cardHistory.value?.last_readings?.[id]
  const age=last?secondsNow()-last:0
  historyDays.value=[30,90,180,365,730].find(days=>age<=days*86400)??0
  page.value='history'
}
function beginSetup(device){setup.value=device}
async function addDevice(device,configuration=null){
  if(settings.value.tracked===null){notice.value=t('ui.espera_a_que_termine_la_primera_busqueda');return}
  settings.value.tracked=selected(settings.value.tracked,device.id,true)
  deviceOption(device.id,'hidden',false)
  if(typeof configuration==='number'){
    settings.value.manual_devices[device.id]={name:device.name,category:device.category,percent:configuration,at:Math.floor(secondsNow())}
  } else if(configuration){
    settings.value.calibrated_devices[device.id]={name:device.name,category:device.category,...configuration}
  }
  if(await save()) {
    if(!native && typeof configuration==='number'){
      const manual={...settings.value.manual_devices[device.id],id:device.id,source:'manual',level:{percent:configuration}}
      snapshot.value={...snapshot.value,devices:[...snapshot.value.devices,manual]}
    }
    page.value='devices'
    if(configuration && typeof configuration==='object') void search()
  }
}
function changeManual(device,event){
  const saved=settings.value.manual_devices[device.id]
  if(!saved) return
  saved.percent=Math.min(100,Math.max(0,Math.round(Number(event.target.value)||0)))
  event.target.value=saved.percent
  saved.at=Math.floor(secondsNow())
}
async function checkDevice(){diagnostic.value=true;await search()}
</script>

<template>
  <div class="shell" :inert="closing" :data-theme="profile.theme.mode" :class="{'reduce-motion':settings.reduce_motion}" :data-view="page">
    <WindowBar @error="report" @minimized="minimized=$event"/>
    <aside class="sidebar">
      <nav :aria-label="t('ui.secciones')">
        <button v-for="[id,title,icon] in nav" :key="id" :aria-current="(page===id || id==='devices' && page==='history')?'page':undefined" @click="id==='health'?openHealth():page=id">
          <component :is="icon" :size="18"/>{{title}}
        </button>
      </nav>
    </aside>
    <main class="workspace">
      <div class="view-content" :class="{'settings-content':page==='settings','devices-content':page==='devices'}">
      <div v-if="saveIssue" class="feedback error save-issue" role="alert">
        <p>{{t('ui.no_se_guardaron_los_ajustes')}} {{saveIssue}}</p>
        <button type="button" class="button" @click="save">{{t('ui.reintentar_guardado')}}</button>
      </div>
      <p v-if="error || snapshot.message || snapshot.diagnostic?.upower_error" class="feedback error" role="alert">{{error || snapshot.message || snapshot.diagnostic?.upower_error}}</p>
      <p v-if="notice" class="feedback" role="status">{{notice}}</p>
      <div v-if="native && ready && !settings.update_prompt_seen && !settings.check_updates" class="feedback update-consent">
        <p>{{t('updates.consent')}}</p>
        <div class="actions">
          <button @click="settings.update_prompt_seen=true;settings.check_updates=true">{{t('updates.enable')}}</button>
          <button @click="settings.update_prompt_seen=true">{{t('updates.decline')}}</button>
        </div>
      </div>
      <div v-if="snapshot.updates?.available && page!=='settings'" class="feedback" role="status">{{t('updates.available',{version:snapshot.updates.available})}} <button @click="page='settings'">{{t('updates.releases')}}</button></div>
      <DevicesView v-if="page==='devices'" :shown-devices="shownDevices" :settings="settings" :overlay-readable="snapshot.overlay_readable"
        :reading-ages="readingAges" :card-history="cardHistory" :loading-card-history="loadingCardHistory" :searching="searching" :ready="ready"
        :prefs="prefs" :device-option="deviceOption" @refresh="search()" @discover="page='discover'"
        @open-history="openHistory" @open-health="openHealth" @manual-level="changeManual"/>

      <template v-else-if="page==='discover'">
        <header class="view-heading">
          <div><h1>{{setup?t('ui.configurar_dispositivo'):t('ui.anadir_dispositivo')}}</h1><p aria-live="polite">{{setup?setup.name:t('ui.elige_un_dispositivo_para_seguir_su_bateria')}}</p></div>
          <button v-if="setup" @click="setup=null"><ArrowLeft :size="14"/> {{t('ui.volver')}}</button>
          <button v-else :disabled="!ready || searching" @click="search(true)"><RefreshCw :size="14" :class="{spinning:searching}"/> {{t('ui.volver_a_buscar')}}</button>
        </header>
        <SetupCalibration v-if="setup" :device="setup" :native="native" @save="configuration=>addDevice(setup,configuration)"/>
        <section v-else class="discover" :aria-label="t('ui.dispositivos_encontrados')" :aria-busy="searching">
          <div v-for="device in foundDevices" :key="device.id" class="discover-row card">
            <DeviceIcon :row="device" :size="20"/>
            <div>
              <div class="discover-title"><strong>{{name(device)}}</strong><span v-if="device.supported && !receiverOnly(device)" class="compatibility">{{t('ui.compatible')}}</span></div>
              <small v-if="receiverOnly(device)">{{t('ui.receptor_conectado_enciende_los_audifonos_y_vuelve_a_buscar')}}</small>
              <small v-else>{{device.manufacturer || (device.connection==='bluetooth'?'Bluetooth':sources[device.source]) || 'HID'}}{{device.channels?' · '+plural('device.channels',device.channels):''}}</small>
            </div>
            <small v-if="receiverOnly(device)">{{t('ui.sin_lectura')}}</small>
            <button v-else-if="device.supported" class="primary" :disabled="searching" @click="addDevice(device)">{{t('ui.anadir')}}</button>
            <button v-else class="primary" :disabled="searching" @click="beginSetup(device)">{{t('ui.configurar')}}</button>
          </div>
          <div v-if="!foundDevices.length && (searching || !snapshot.diagnostic?.upower_error)" class="empty">
            <h2>{{searching?t('ui.buscando_dispositivos'):t('ui.no_hay_dispositivos_nuevos')}}</h2>
            <p v-if="!searching">{{t('ui.conecta_un_dispositivo_y_pulsa_volver_a_buscar')}}</p>
            <button v-if="native && snapshot.diagnostic?.platform !== 'linux' && !searching" @click="action('bluetooth_settings')"><Bluetooth :size="14"/> {{t('ui.abrir_bluetooth_de_windows')}}</button>
          </div>
        </section>
      </template>

      <BatteryHealthView v-else-if="page==='health'" :native="native" :visible="panelVisible && ready"
        :device="healthDevice" :prefs="prefs" :revision="snapshot.revision" :power-revision="snapshot.power_revision"
        @option="deviceOption"/>

      <template v-else-if="page==='history'">
        <header class="view-heading"><h1>{{t('ui.historial')}}</h1></header>
        <History :native="native" :visible="panelVisible" :enabled="settings.history" :on-error="report" :revision="historyRevision" :initial-device="historyDevice" :initial-days="historyDays"/>
      </template>

      <SettingsView v-else v-model:placement-key="placementKey" v-model:shortcut-draft="shortcutDraft"
        :settings="settings" :profile="profile" :snapshot="snapshot" :selectable-devices="selectableDevices" :ready="ready"
        :native="native" :searching="searching" :flush="save" :reload="sync" :diagnostic="diagnostic" :prefs="prefs" :action="action"
        @check-device="checkDevice" @open-history="openHistory()" @notice="notice=$event"/>
      </div>
    </main>
    <div v-if="batteryToast" class="battery-toast" role="status" aria-live="polite">
      <span class="battery-toast-icon"><BatteryLow :size="23" aria-hidden="true"/></span>
      <div><strong>{{t('ui.bateria_baja')}}</strong><p>{{batteryToast.name}} · {{levelText(batteryToast.level)}}</p><small v-if="batteryToast.preview">{{t('ui.notificacion_de_prueba')}}</small></div>
      <button type="button" :aria-label="t('ui.cerrar_notificacion')" @click="closeBatteryToast"><X :size="16"/></button>
    </div>
  </div>
</template>
