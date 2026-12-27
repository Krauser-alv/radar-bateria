<script setup>
import {computed} from 'vue'
import {CheckCircle2,ChevronDown,Download,RefreshCw,ShieldCheck,ArrowUpCircle,AlertCircle} from 'lucide-vue-next'
import {version} from '../package.json'
import {t,regionalLocale} from './i18n.js'
import SettingRow from './SettingRow.vue'
import SwitchControl from './SwitchControl.vue'

const props=defineProps({settings:Object,snapshot:Object,action:Function})
const info=computed(()=>props.snapshot.updates??{})
const installed=computed(()=>props.snapshot.diagnostic?.version || version)
const lastCheck=computed(()=>info.value.last_check?new Intl.DateTimeFormat(regionalLocale.value,{dateStyle:'medium',timeStyle:'short'}).format(info.value.last_check*1000):null)
const busy=computed(()=>info.value.checking || ['downloading','installing'].includes(info.value.transfer))
const ready=computed(()=>info.value.transfer==='ready')
const status=computed(()=>{
  const u=info.value
  if(u.transfer==='installing')return t('update.installing')
  if(u.transfer==='downloading')return t('update.downloading')
  if(u.checking)return t('ui.comprobando')
  if(u.available)return t(ready.value?'update.ready':'updates.available',{version:u.available})
  if(u.failed)return t('updates.failed')
  if(u.pending_package)return t('updates.incompatible',{version:u.pending_package})
  if(u.remind_after)return t('updates.reminder_set')
  if(u.skipped)return t('updates.skipped',{version:u.skipped})
  return t(u.checked?'updates.current':'update.initial')
})
function toggle(value){
  props.settings.update_prompt_seen=true
  props.settings.check_updates=value
  if(!value && info.value.auto_download) void props.action('manual_download')
}
</script>

<template>
  <div class="update-panel" :class="{available:info.available}">
    <div class="update-summary">
      <div class="update-heading">
        <span class="update-icon"><component :is="busy?RefreshCw:ready?ShieldCheck:info.available?ArrowUpCircle:info.failed?AlertCircle:info.checked?CheckCircle2:RefreshCw" :size="21" :class="{spinning:busy}"/></span>
        <div><strong role="status">{{status}}</strong>
          <small>Radar {{installed}} · {{info.distribution && info.distribution!=='unknown'?t('updates.format.'+info.distribution):t('about.channel')}}</small>
        </div>
      </div>
      <button v-if="!busy && !info.available" @click="action('check_updates')"><RefreshCw :size="14"/>{{t('updates.check')}}</button>
    </div>
    <progress v-if="busy" :aria-label="status"/>
    <p v-if="info.transfer==='failed'" role="alert">{{t('updates.install_error')}}</p>
    <p v-if="ready">{{t('update.verified')}} <template v-if="['deb','rpm'].includes(info.distribution)">{{t('update.permission')}}</template></p>
    <details v-if="info.notes" class="notes">
      <summary>{{t('updates.whats_new')}} <ChevronDown :size="14"/></summary>
      <p class="update-notes">{{info.notes}}</p>
    </details>
    <div class="update-actions" v-if="!busy && info.available">
      <button v-if="info.package && info.distribution!=='unknown'" class="primary-update" @click="action(ready?'install_update':'download_update')">
        <component :is="ready?RefreshCw:Download" :size="15"/>{{t(ready?'update.install':'updates.package')}}
      </button>
      <button v-else @click="action('open_releases')">{{t('updates.releases')}}</button>
      <button @click="action('remind_update')">{{t('updates.remind')}}</button>
      <button class="skip-update" @click="action('skip_update')">{{t('updates.skip')}}</button>
    </div>
    <small v-if="lastCheck">{{t('updates.last_check',{date:lastCheck})}}</small>
  </div>
  <SettingRow :title="t('updates.auto')" :hint="t('updates.auto_hint')">
    <SwitchControl :model-value="settings.check_updates" :label="t('updates.auto')" @update:model-value="toggle"/>
  </SettingRow>
  <SettingRow v-if="settings.check_updates" :title="t('update.auto')" :hint="t('update.autoHint')">
    <SwitchControl :model-value="!!info.auto_download" :label="t('update.auto')" @update:model-value="action($event?'auto_download':'manual_download')"/>
  </SettingRow>
</template>

<style scoped>
.update-panel { display:grid; gap:12px; padding:17px; border-bottom:1px solid var(--border); }
.update-panel.available { background:linear-gradient(120deg,var(--tint),transparent); }
.update-summary { display:flex; align-items:center; justify-content:space-between; gap:12px; flex-wrap:wrap; }
.update-heading { flex:1 1 205px; min-width:0; overflow-wrap:anywhere; display:flex; align-items:center; gap:12px; }
.update-icon { color:var(--accent); display:grid; place-items:center; width:40px; height:40px; flex:none; background:var(--tint); border-radius:13px; }
.update-heading strong { font-size:15px; line-height:1.35; }
.update-heading small { margin-top:4px; }
.update-panel small { display:block; color:var(--muted); font-size:12px; }
.update-panel p { margin:0; font-size:13px; line-height:1.5; overflow-wrap:anywhere; }
.update-actions { display:flex; flex-wrap:wrap; gap:8px; }
.settings-card .update-actions .primary-update { background:var(--accent); color:var(--accent-ink); font-weight:650; }
.settings-card .update-actions .skip-update { color:var(--muted); border-color:transparent; background:transparent; }
.notes summary { display:flex; gap:6px; align-items:center; font-size:13px; font-weight:600; }
.notes[open] summary svg { transform:rotate(180deg); }
.notes p { padding-top:10px; max-height:180px; overflow:auto; white-space:pre-line; }
progress { width:100%; height:5px; accent-color:var(--accent); }
</style>
