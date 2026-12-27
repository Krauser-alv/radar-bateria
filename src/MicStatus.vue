<script setup>
import {computed} from 'vue'
import {Mic,MicOff} from 'lucide-vue-next'
import {t} from './i18n.js'
const props=defineProps({muted:{type:Boolean,default:null}})
const label=computed(()=>t(props.muted?'mic.muted':'mic.unmuted'))
</script>

<template>
  <span v-if="muted!=null" class="mic-state" :class="{muted}" role="img" :aria-label="label" :title="label">
    <component :is="muted?MicOff:Mic" :size="18" aria-hidden="true"/>
  </span>
</template>
