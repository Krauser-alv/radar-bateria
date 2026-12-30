<script setup>
import {computed,ref,watch} from 'vue'
import {invoke} from '@tauri-apps/api/core'
import {ChevronDown} from 'lucide-vue-next'
import {formatNumber,regionalLocale,t} from './i18n.js'

const props=defineProps({settings:Object,native:Boolean,flush:Function,reload:Function})
defineEmits(['open-history'])
const open=ref(false), info=ref(null), busy=ref(false), message=ref(''), affected=ref(null)
const retentionDialog=ref(null), restoreDialog=ref(null)
const draft=ref(props.settings.retention || 90)
const backupFirst=ref(true), restoreMode=ref('history')
const backupSize=computed(()=>info.value?formatNumber(info.value.bytes/1048576,{maximumFractionDigits:2})+' MiB':'—')
const backupDate=computed(()=>info.value?.last_backup?new Intl.DateTimeFormat(regionalLocale.value,{dateStyle:'medium',timeStyle:'short'}).format(info.value.last_backup*1000):t('data.no_backup'))
const currentRetention=computed(()=>props.settings.retention===0?t('history.keep_forever'):t('data.days',{days:props.settings.retention}))

function failure(error){
  message.value=String(error?.message ?? error)
}
async function refresh(){
  if(!props.native || !open.value)return
  try{info.value=await invoke('storage_info')}catch(error){failure(error)}
}
watch(open,()=>{if(open.value)void refresh()})
watch(()=>props.settings.retention,value=>{if(value)draft.value=value})

async function manageBackup(mode){
  if(busy.value || !props.native)return
  busy.value=true
  message.value=''
  try{
    if(!await props.flush())return
    if(await invoke('history_backup',{mode})){
      message.value=t(mode==='create'?'history.backup_saved':mode==='complete'?'data.complete_restored':'history.restored')
      await props.reload()
      await refresh()
    }
  } catch(error){failure(error)}
  finally{busy.value=false}
}
function askRestore(mode){
  restoreMode.value=mode
  restoreDialog.value.showModal()
}
async function reviewRetention(days){
  if(busy.value || days===props.settings.retention)return
  if(!props.native){props.settings.retention=days;return}
  busy.value=true
  message.value=''
  try{
    if(!await props.flush())return
    const current=props.settings.retention
    if(days===0 || (current!==0 && days>=current)){
      props.settings.retention=days
      if(!await props.flush())return
      await refresh()
      return
    }
    affected.value=await invoke('retention_preview',{days})
    backupFirst.value=true
    retentionDialog.value.showModal()
  }catch(error){failure(error)}
  finally{busy.value=false}
}
async function confirmRetention(){
  const preview=affected.value
  if(!preview || busy.value)return
  busy.value=true
  message.value=''
  try{
    await invoke('apply_retention',{days:preview.days,backupFirst:backupFirst.value})
    affected.value=null
    retentionDialog.value.close()
    await props.reload()
    await refresh()
  }catch(error){
    affected.value=null
    retentionDialog.value.close()
    failure(error)
  }finally{busy.value=false}
}
function cancelRetention(){
  if(!affected.value)return
  affected.value=null
  void invoke('cancel_retention').catch(failure)
}
</script>

<template>
  <details class="settings-details" @toggle="open=$event.target.open">
    <summary>{{t('data.title')}} <ChevronDown :size="14" aria-hidden="true"/></summary>
    <div class="settings-detail-body">
      <label class="check-line"><input type="checkbox" v-model="settings.history"/> {{t('ui.guardar_lecturas_de_bateria')}}</label>
      <div v-if="native" class="data-summary">
        <dl v-if="info">
          <div><dt>{{t('data.devices')}}</dt><dd>{{info.counts?formatNumber(info.counts.devices):'—'}}</dd></div>
          <div><dt>{{t('data.readings')}}</dt><dd>{{info.counts?formatNumber(info.counts.readings):'—'}}</dd></div>
          <div><dt>{{t('data.size')}}</dt><dd>{{backupSize}}</dd></div>
          <div><dt>{{t('data.last_backup')}}</dt><dd>{{backupDate}}</dd></div>
          <div><dt>{{t('data.retention')}}</dt><dd>{{currentRetention}}</dd></div>
        </dl>
        <p v-else role="status">{{t('data.loading')}}</p>
      </div>
      <p v-if="settings.retention>0" class="muted">{{t('data.old_limit')}}</p>
      <div class="actions">
        <button v-if="settings.retention!==0" :disabled="busy" @click="reviewRetention(0)">{{t('data.keep')}}</button>
        <label class="field">{{t('ui.retencion_dias')}}<input v-model.number="draft" type="number" min="7" max="730" :disabled="busy" :aria-valuetext="draft+' '+t('ui.dias')" /></label>
        <button :disabled="busy || !Number.isInteger(draft) || draft<7 || draft>730 || draft===settings.retention" @click="reviewRetention(draft)">{{t('data.apply_limit')}}</button>
      </div>
      <button @click="$emit('open-history')">{{t('ui.abrir_historial')}}</button>
      <template v-if="native">
        <p class="muted">{{t('history.backup_hint')}}</p>
        <div class="actions">
          <button :disabled="busy || !info?.counts" @click="manageBackup('create')">{{t('history.backup')}}</button>
          <button :disabled="busy || !info?.counts" @click="askRestore('history')">{{t('history.restore')}}</button>
          <button :disabled="busy || !info?.counts" @click="askRestore('complete')">{{t('data.restore_complete')}}</button>
          <button @click="invoke('open_data_folder').catch(failure)">{{t('data.open_folder')}}</button>
        </div>
      </template>
      <p v-if="message" role="status">{{message}}</p>
    </div>
  </details>
  <dialog ref="retentionDialog" class="history-confirmation" aria-labelledby="retention-title" @close="cancelRetention" @cancel="busy && $event.preventDefault()">
    <h2 id="retention-title">{{t('data.confirm_limit')}}</h2>
    <p v-if="affected">{{t('data.impact',{days:affected.days,readings:formatNumber(affected.impact.readings),devices:formatNumber(affected.impact.devices)})}}</p>
    <p>{{t('data.cleanup_notice')}}</p>
    <label class="check-line"><input v-model="backupFirst" type="checkbox" :disabled="busy"/> {{t('data.backup_first')}}</label>
    <div class="actions">
      <button autofocus :disabled="busy" @click="retentionDialog.close()">{{t('ui.cancelar')}}</button>
      <button class="confirm-delete" :disabled="busy" @click="confirmRetention">{{t('data.confirm_limit')}}</button>
    </div>
  </dialog>
  <dialog ref="restoreDialog" class="history-confirmation" aria-labelledby="restore-data-title">
    <h2 id="restore-data-title">{{t(restoreMode==='complete'?'data.restore_complete':'history.restore')}}</h2>
    <p>{{t(restoreMode==='complete'?'data.restore_complete_hint':'history.restore_hint')}}</p>
    <div class="actions">
      <button autofocus @click="restoreDialog.close()">{{t('ui.cancelar')}}</button>
      <button class="confirm-delete" @click="restoreDialog.close();manageBackup(restoreMode)">{{t('history.restore_confirm')}}</button>
    </div>
  </dialog>
</template>
