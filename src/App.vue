<script setup>
import {t,language,setLanguage} from './i18n.js'
import {computed,defineAsyncComponent,onMounted,onUnmounted,ref,shallowRef,watch} from 'vue'
import {invoke,isTauri} from '@tauri-apps/api/core'
import {getCurrentWebviewWindow} from '@tauri-apps/api/webviewWindow'
import {ArrowLeft,Activity,BatteryLow,BatteryMedium,Plus,Settings2,X} from 'lucide-vue-next'
import DevicesView from './DevicesView.vue'
import WindowBar from './WindowBar.vue'
import NavigationBar from './NavigationBar.vue'
import {discoveryGroups} from './discovery.js'
import {appName,chargeScore,clone,defaults,levelText} from './model.js'
import {usePreferences} from './usePreferences.js'

const BatteryHealthView=defineAsyncComponent(()=>import('./BatteryHealthView.vue'))
const History=defineAsyncComponent(()=>import('./History.vue'))
const AboutView=defineAsyncComponent(()=>import('./AboutView.vue'))
const SettingsView=defineAsyncComponent(()=>import('./SettingsView.vue'))
const DiscoverDevices=defineAsyncComponent(()=>import('./DiscoverDevices.vue'))
const SetupCalibration=defineAsyncComponent(()=>import('./SetupCalibration.vue'))
const native=isTauri()
const nav=computed(()=>[['devices',t('navigation.devices'),BatteryMedium],['discover',t('navigation.add'),Plus],['health',t('navigation.health'),Activity],['settings',t('navigation.settings'),Settings2]])
const page=ref('devices')
const settingsSection=ref('appearance')
const settingsTarget=ref({id:'',request:0})
function openSettings(section='appearance',target=''){
  settingsSection.value=section
  if(target) settingsTarget.value={id:target,request:settingsTarget.value.request+1}
  page.value='settings'
}
function navigate(id,deviceId='',settingId=''){
  if(id==='devices'||id==='discover'||id==='about'){page.value=id;return}
  if(id==='health'){openHealth(deviceId);return}
  if(id==='settings'){openSettings('appearance',settingId);return}
  if(id==='history'){openHistory(deviceId);return}
  if(['appearance','indicator','notifications','monitoring','data','support'].includes(id))openSettings(id,settingId)
}
const appearance=computed(()=>settings.value.appearance ?? defaults().appearance)
const discoveryGroupsData=computed(()=>discoveryGroups(snapshot.value,settings.value))
const pendingDevices=computed(()=>ready.value?discoveryGroupsData.value.pending:0)
const settings=ref(defaults())
const snapshot=shallowRef({devices:[],known_devices:[],discovery:[],overlay_devices:[],overlay_readable:[],rows:[],screens:[],demo:0,notices:[],searching:false,search_completed:0})
watch([()=>settings.value.language,()=>snapshot.value.system_language],([preference,system])=>setLanguage(preference,system??navigator.language),{immediate:true,flush:'sync'})
const ready=ref(!native),error=ref(''),notice=ref(''),searchPending=ref(false), discoveryStarted=ref(false)
const placementKey=ref('group'),historyRevision=ref(0),shortcutDraft=ref(settings.value.shortcut)
const cardHistory=shallowRef(null), readingAges=ref({}), setup=ref(null), diagnostic=ref(false)
const historyDevice=ref(''),historyDays=ref(30),loadingCardHistory=ref(false),historyNavigationRequest=ref(0)
const batteryToast=ref(null)
const healthDevice=ref(''),healthNavigationRequest=ref(0)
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
const tracked=id=>settings.value.tracked===null || settings.value.tracked.includes(id)
const shownDevices=computed(()=>{
  const score=d=>chargeScore(d.level) ?? 101
  const rank=new Map(settings.value.device_order.map((id,index)=>[id,index]))
  const devices=new Map((snapshot.value.known_devices??[]).map(d=>[d.id,{...d,level:'unknown',offline:true}]))
  for(const device of snapshot.value.devices) devices.set(device.id,device)
  for(const device of snapshot.value.internal_devices??[]) devices.set(device.id,device)
  return [...devices.values()].filter(d=>(d.category==='internal' || tracked(d.id)) && !settings.value.devices[d.id]?.hidden).sort((a,b)=>settings.value.manual_order
    ? (rank.get(a.id)??256)-(rank.get(b.id)??256) : Number(!!a.offline)-Number(!!b.offline) || score(a)-score(b))
})
const visibleReadings=computed(()=>page.value==='devices' && panelVisible.value
  ? shownDevices.value.filter(device=>!device.offline && !device.charging && device.source!=='manual')
  : [])
const healthReadings=computed(()=>JSON.stringify(snapshot.value.devices.filter(d=>tracked(d.id) && !prefs(d.id).hidden)
  .map(d=>[d.id,d.source,d.connection,d.level,d.charging])))
const showCardHistory=computed(()=>native && ready.value && panelVisible.value && !closing.value && page.value==='devices' &&
  settings.value.history && shownDevices.value.length>0)
const activeNav=computed(()=>page.value==='about'?'settings':page.value==='history'?'devices':page.value)
const selectableDevices=computed(()=>{
  const ids=new Set(snapshot.value.overlay_devices)
  return snapshot.value.devices.filter(d=>ids.has(d.id) && !prefs(d.id).hidden)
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
  afterSave:()=>{if(mounted && panelVisible.value && !closing.value) void sync().catch(report)},
})

async function sync(){
  if(!native) return
  const sequence=++syncSequence
  const result=await invoke('snapshot')
  if(!mounted || sequence!==syncSequence) return
  const searchCompleted=result.search_completed>snapshot.value.search_completed
  const cardsWereVisible=showCardHistory.value
  snapshot.value=result
  if(import.meta.env.DEV && initialSnapshot && result.discovery_review){
    page.value='discover'
  }else if(initialSnapshot && result.health_review){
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
  if(next!=='settings' && settingsTarget.value.id) settingsTarget.value={id:'',request:settingsTarget.value.request}
  notice.value='';error.value='';setup.value=null
  document.querySelector('.workspace')?.scrollTo(0,0)
  if(next==='discover' && ready.value) void search(true)
})
watch(ready,active=>{if(active && page.value==='discover') void search(true)})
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
      for(const [event,listener] of [['volt-exit-request',flushPanelExit],['volt-change',()=>{
        if(panelVisible.value || searchPending.value || snapshot.value.searching) void sync().catch(report)
      }]]){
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
  try {
    if(await action(discover?'discover':'refresh') && discover) discoveryStarted.value=true
  }
  finally {searchPending.value=false}
}
function prefs(id){
  return settings.value.devices[id] ?? defaultOptions
}
function name(device){return prefs(device.id).alias||device.name}
function deviceOption(id,key,value){settings.value.devices[id]={...prefs(id),[key]:value}}
async function refreshCards(){
  if(!mounted || !showCardHistory.value) return
  const request=++cardHistoryRequest
  loadingCardHistory.value=true
  if(cardHistoryPending){cardHistoryQueued=true;return}
  cardHistoryPending=true
  const isCurrent=()=>mounted && showCardHistory.value && request===cardHistoryRequest
  try {
    const histories=await invoke('card_history')
    if(isCurrent()) cardHistory.value=histories
  } catch {
    if(isCurrent()) cardHistory.value=null
  } finally {
    if(isCurrent()) loadingCardHistory.value=false
    cardHistoryPending=false
    if(cardHistoryQueued){
      cardHistoryQueued=false
      void refreshCards()
    }
  }
}
function openHealth(id=''){
  healthDevice.value=id
  healthNavigationRequest.value++
  page.value='health'
}
function openHistory(id=''){
  historyDevice.value=id
  const last=cardHistory.value?.last_readings?.[id]
  const age=last?secondsNow()-last:0
  historyDays.value=[30,90,180,365,730].find(days=>age<=days*86400)??0
  historyNavigationRequest.value++
  page.value='history'
}
function beginSetup(device){setup.value=device}
async function addDevices(devices,configuration=null){
  if(settings.value.tracked===null){notice.value=t('ui.espera_a_que_termine_la_primera_busqueda');return}
  const ids=new Set(settings.value.tracked)
  for(const device of devices) ids.add(device.id)
  if(ids.size>256){notice.value=t('discover.limit');return}
  settings.value.tracked=[...ids]
  const [device]=devices
  if(devices.length===1 && prefs(device.id).hidden) deviceOption(device.id,'hidden',false)
  if(typeof configuration==='number'){
    const previous=settings.value.manual_devices[device.id]
    settings.value.manual_devices[device.id]={...previous,name:device.name,category:device.category,percent:configuration,at:Math.floor(secondsNow())}
  } else if(configuration){
    settings.value.calibrated_devices[device.id]={name:device.name,category:device.category,...configuration}
  }
  if(await save()) {
    if(!native && typeof configuration==='number'){
      const manual={...settings.value.manual_devices[device.id],id:device.id,source:'manual',level:{percent:configuration}}
      snapshot.value={...snapshot.value,devices:[...snapshot.value.devices.filter(d=>d.id!==device.id),manual]}
    }
    page.value='devices'
    if(configuration && typeof configuration==='object') void search()
  }
}
function changeManual(device,event){
  const saved=settings.value.manual_devices[device.id]
  if(!saved) return
  const level=event.target.valueAsNumber
  if(!Number.isInteger(level) || level<0 || level>100){event.target.value=saved.percent;return}
  saved.percent=level
  saved.at=Math.floor(secondsNow())
}
async function changeBatteryMode(id,mode){
  const saved=settings.value.manual_devices[id]
  if(!saved) return
  saved.mode=mode
  if(await save() && mode!=='manual' && !snapshot.value.devices.some(d=>d.id===id && d.source!=='manual')) void search()
}
async function checkDevice(){diagnostic.value=true;await search()}
</script>

<template>
  <div class="shell" :inert="closing" :data-theme="profile.theme.mode" :data-palette="appearance.palette"
    :class="{'reduce-motion':settings.reduce_motion,'starting':native && !ready}" :data-view="page"
    :data-memory-saver="native && snapshot.diagnostic?.platform==='windows' && settings.software_rendering || undefined"
    :data-navigation="settings.navigation==='rail'?'rail':'dock'" :data-rail-expanded="settings.rail_expanded?'true':'false'"
    :data-reduce-transparency="snapshot.reduce_transparency?'true':'false'">
    <WindowBar :icon="appearance.icon" :devices="shownDevices" :device-name="name" :linux="snapshot.diagnostic?.platform==='linux'" @navigate="navigate" @error="report" @minimized="minimized=$event"/>
    <NavigationBar :navigation="settings.navigation==='rail'?'rail':'dock'" :expanded="!!settings.rail_expanded" :items="nav" :active="activeNav" :pending="pendingDevices" :devices="settings.navigation==='rail'?shownDevices:undefined" :name="name" :appearance="settings.appearance" :profile="profile" @navigate="navigate" @toggle-expanded="settings.rail_expanded=!settings.rail_expanded"/>
    <main class="workspace" :inert="snapshot.updates?.transfer==='installing'">
      <div class="view-content" :class="{'settings-content':page==='settings' || page==='about','devices-content':page==='devices'}">
      <div v-if="saveIssue" class="feedback error save-issue" role="alert">
        <p>{{t('ui.no_se_guardaron_los_ajustes')}} {{saveIssue}}</p>
        <button type="button" class="button" @click="save">{{t('ui.reintentar_guardado')}}</button>
      </div>
      <p v-if="error || snapshot.message || snapshot.diagnostic?.upower_error" class="feedback error" role="alert">{{error || snapshot.message || snapshot.diagnostic?.upower_error}}</p>
      <p v-if="notice" class="feedback" role="status">{{notice}}</p>
      <div v-if="native && ready && page==='devices' && !snapshot.updates?.installed && !settings.update_prompt_seen && !settings.check_updates" class="feedback update-consent">
        <p>{{t('updates.consent')}}</p>
        <div class="actions">
          <button class="button" @click="settings.update_prompt_seen=true;settings.check_updates=true">{{t('updates.enable')}}</button>
          <button class="button" @click="settings.update_prompt_seen=true">{{t('updates.decline')}}</button>
        </div>
      </div>
      <div v-if="(snapshot.updates?.installed || snapshot.updates?.news_pending) && ready && page==='devices'" class="feedback update-consent">
        <div><strong>{{t(snapshot.updates.installed?'update.success':'about.installed',{version:snapshot.diagnostic.version})}}</strong><p v-if="snapshot.updates.news_pending">{{t('about.summary')}}</p></div>
        <button class="button" @click="action('ack_update')">{{t('about.dismiss')}}</button>
      </div>
      <div v-if="snapshot.updates?.available && page!=='settings' && page!=='about'" class="feedback update-consent" role="status">{{t('updates.available',{version:snapshot.updates.available})}} <button class="button" @click="navigate('about')">{{t('update.review')}}</button></div>
      <DevicesView :mics="snapshot.mics" v-if="page==='devices'" :pending="pendingDevices" :linux="snapshot.diagnostic?.platform==='linux'"
        :can-show-hud="native && (snapshot.hud_capabilities?.floating || snapshot.hud_capabilities?.compact)"
        :hud-available="Boolean(snapshot.overlay_readable?.length || snapshot.hud_capabilities?.compact)"
        :hud-open="snapshot.hud_capabilities?.floating ? settings.enabled : snapshot.compact_open"
        @show-hud="snapshot.hud_capabilities?.floating?settings.enabled=!settings.enabled:action('compact_indicator')" :shown-devices="shownDevices" :settings="settings" :overlay-readable="snapshot.overlay_readable"
        :reading-ages="readingAges" :card-history="cardHistory" :loading-card-history="loadingCardHistory" :searching="searching" :ready="ready"
        :prefs="prefs" :device-option="deviceOption" @refresh="search()" @discover="navigate('discover')"
        @open-history="openHistory" @open-health="openHealth" @manual-level="changeManual" @battery-mode="changeBatteryMode"/>

      <template v-else-if="page==='discover'">
        <template v-if="setup">
          <header class="view-heading">
            <div><h1>{{t('ui.configurar_dispositivo')}}</h1><p>{{name(setup)}}</p></div>
            <button @click="setup=null"><ArrowLeft :size="14" aria-hidden="true"/> {{t('ui.volver')}}</button>
          </header>
          <SetupCalibration :device="setup" :native="native" @save="configuration=>addDevices([setup],configuration)" />
        </template>
        <DiscoverDevices v-else :snapshot="snapshot" :settings="settings" :ready="ready" :native="native" :groups="discoveryGroupsData"
          :searched="discoveryStarted" :searching="searching" @search="search(true)" @add="addDevices([$event])" @add-all="addDevices"
          @review="beginSetup" @history="openHistory" @bluetooth="action('bluetooth_settings')" @error="report" />
      </template>

      <BatteryHealthView v-else-if="page==='health'" :native="native" :visible="panelVisible && ready"
        :device="healthDevice" :navigation-request="healthNavigationRequest" :prefs="prefs" :revision="snapshot.revision" :power-revision="snapshot.power_revision" :readings="healthReadings"
        @option="deviceOption"/>

      <template v-else-if="page==='history'">
        <header class="view-heading"><h1>{{t('ui.historial')}}</h1></header>
        <History :native="native" :visible="panelVisible" :enabled="settings.history" :on-error="report" :revision="historyRevision" :initial-device="historyDevice" :initial-days="historyDays" :navigation-request="historyNavigationRequest"/>
      </template>

      <AboutView v-else-if="page==='about'" :native="native" :settings="settings" :snapshot="snapshot" :action="action" @back="page='settings'"/>
      <SettingsView v-else @about="navigate('about')" v-model:category="settingsSection" v-model:placement-key="placementKey" v-model:shortcut-draft="shortcutDraft" :target="settingsTarget"
        :settings="settings" :profile="profile" :snapshot="snapshot" :selectable-devices="selectableDevices" :ready="ready"
        :native="native" :searching="searching" :flush="save" :reload="sync" :diagnostic="diagnostic" :prefs="prefs" :action="action" :visible="panelVisible"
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
