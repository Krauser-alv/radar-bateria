<script setup>
import {computed} from 'vue'
import {Mic,MicOff,MicVocal} from 'lucide-vue-next'
import {t} from './i18n.js'
const props=defineProps({muted:{type:Boolean,default:null},showUnknown:Boolean})
const label=computed(()=>t(props.muted==null?'redesign.mic_unknown':props.muted?'mic.muted':'mic.unmuted'))
</script>

<template>
  <span v-if="muted!=null || showUnknown" class="mic-state" :class="{muted: muted===true, unknown: muted==null}" role="img" :aria-label="label" :title="label">
    <component :is="muted==null?MicVocal:muted?MicOff:Mic" :size="18" aria-hidden="true"/>
  </span>
</template>
