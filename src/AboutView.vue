<script setup>
import {computed,ref} from 'vue'
import {invoke} from '@tauri-apps/api/core'
import {ArrowLeft,ArrowUpRight,Bug,Check,ChevronDown,Copy,FolderOpen,Globe,History,Lightbulb,Star} from 'lucide-vue-next'
import {t,language} from './i18n.js'
import {appName} from './model.js'
import {version} from '../package.json'
import BrandMark from './BrandMark.vue'
import UpdateSettings from './UpdateSettings.vue'
import SettingRow from './SettingRow.vue'
import SwitchControl from './SwitchControl.vue'

const props=defineProps({native:Boolean,settings:Object,snapshot:Object,action:Function})
defineEmits(['back'])
const installed=computed(()=>props.snapshot.diagnostic?.version || version)
const links=[['web',Globe],['notes',History],['bug',Bug],['idea',Lightbulb],['project',Star]]
const copied=ref(false),message=ref('')
async function copyVersion(){
  message.value=''
  try{
    await navigator.clipboard.writeText(appName+' '+installed.value)
    copied.value=true
  }catch{message.value=t('about.copyError')}
}
function open(id){
  message.value=''
  if(id==='folder') return invoke('open_data_folder').catch(error=>message.value=String(error))
  const key=['web','notes'].includes(id)?id+'_'+language.value:id
  return props.action('about_link',key)
}
</script>

<template>
  <header class="view-heading">
    <h1>{{t('about.title')}}</h1>
    <button @click="$emit('back')"><ArrowLeft :size="15"/>{{t('ui.volver')}}</button>
  </header>
  <section class="card settings-card about-brand">
    <BrandMark class="about-mark" :variant="settings.appearance?.icon" :size="42"/>
    <div><strong>{{appName}}</strong><p>{{installed}} · {{t('about.channel')}}</p></div>
    <button @click="copyVersion" aria-live="polite"><component :is="copied?Check:Copy" :size="15"/>{{t(copied?'about.copied':'about.copy')}}</button>
  </section>
  <p v-if="message" role="alert" class="feedback">{{message}}</p>
  <div class="settings-layout about-content">
    <div class="settings-column">
      <h2 class="group-label">{{t('about.updates')}}</h2>
      <section class="card settings-card">
        <UpdateSettings v-if="native" :settings="settings" :snapshot="snapshot" :action="action"/>
        <SettingRow v-if="native" :title="t('about.news')" :hint="t('about.newsHint')">
          <SwitchControl :model-value="!!snapshot.updates?.show_news" :label="t('about.news')" @update:model-value="action($event?'enable_news':'disable_news')"/>
        </SettingRow>
        <details class="settings-details">
          <summary>{{t('about.installed',{version:installed})}}<ChevronDown :size="15"/></summary>
          <p>{{t('about.summary')}}</p>
        </details>
        <details class="settings-details">
          <summary>{{t('about.privacy')}}<ChevronDown :size="15"/></summary>
          <p>{{t('about.privacyHint')}}</p>
        </details>
      </section>
      <h2 class="group-label">{{t('about.licenses')}}</h2>
      <section class="card settings-card">
        <p>{{t('about.credits')}}</p>
        <button v-for="key in ['credits','licenses']" :key="key" class="about-link" :disabled="!native" @click="open(key)">
          {{key==='credits'?'Battery Hub':t('about.third')}}<ArrowUpRight :size="16" :aria-label="t('about.external')"/>
        </button>
      </section>
    </div>
    <div class="settings-column">
      <h2 class="group-label">{{t('about.support')}}</h2>
      <section class="card settings-card">
        <template v-for="[key,icon] in links" :key="key">
          <p v-if="key==='bug'" class="about-note">{{t('about.forms')}}</p>
          <button class="about-link" :disabled="!native" @click="open(key)">
            <component :is="icon" :size="18" aria-hidden="true"/>
            <span>{{t('about.'+key)}}
              <small v-if="key==='web'">batteryradar.pages.dev</small>
              <small v-if="key==='project' || key==='notes'">{{t('about.'+key+'Hint')}}</small>
            </span>
            <ArrowUpRight :size="16" :aria-label="t('about.external')"/>
          </button>
        </template>
      </section>
      <p class="about-caption">{{t('about.links')}}</p>
      <section v-if="native" class="card settings-card">
        <button class="about-link" @click="open('folder')"><FolderOpen :size="18"/><span>{{t('data.open_folder')}}<small>{{t('about.folder')}}</small></span></button>
      </section>
    </div>
  </div>
</template>

<style scoped>
.about-brand.card { display:flex; align-items:center; flex-wrap:wrap; gap:14px; padding:18px; background:linear-gradient(110deg,var(--tint),transparent 80%),var(--panel); }
.about-brand strong { font-size:18px; }
.about-brand p { margin:4px 0 0; user-select:text; }
.about-brand div { flex:1 1 150px; }
.about-content { margin-top:18px; }
.about-content .settings-card > p,.about-content .settings-details > p { padding:14px 17px; margin:0; font-size:13px; line-height:1.55; color:var(--muted); }
.about-content .settings-details > p { padding-top:0; }
.about-content .about-note { background:var(--tint); }
.about-content button.about-link { width:100%; display:flex; align-items:center; gap:12px; background:transparent; border:0; border-radius:0; min-height:47px; padding:13px 17px; text-align:left; justify-content:flex-start; color:var(--text); font-size:13.5px; font-weight:600; white-space:normal; }
.about-content .about-link:not(:first-child) { border-top:1px solid var(--border); }
.about-content button.about-link:hover { background:var(--tint); }
.about-link svg { flex:none; color:var(--accent); }
.about-link svg:last-child { margin-left:auto; color:var(--muted); }
.about-link small { display:block; font-weight:400; margin-top:3px; line-height:1.4; overflow-wrap:anywhere; }
.about-caption { margin:9px 4px 18px; color:var(--muted); font-size:12px; }
</style>
