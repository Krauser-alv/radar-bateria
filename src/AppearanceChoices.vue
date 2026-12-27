<script setup>
import BrandMark from './BrandMark.vue'
import {t} from './i18n.js'
const appearance=defineModel({type:Object,required:true})
const palettes=[['emerald','#10b981','#131916'],['blue','#3b82f6','#151d2b'],['violet','#947af6','#191927']]
const icons=['bolt','rings','sweep','hex']
</script>

<template>
  <section id="setting-palette" class="appearance-block" tabindex="-1">
    <h2>{{t('appearance.color')}}</h2>
    <div class="appearance-choices palettes" role="group" :aria-label="t('appearance.color')">
      <button v-for="[id,swatch,base] in palettes" :key="id" type="button" class="card appearance-choice"
        :aria-pressed="appearance.palette===id" @click="appearance.palette=id">
        <span class="appearance-choice-title"><i class="palette-swatch" :style="{'--sample':swatch,'--sample-base':base}"/><strong>{{t('appearance.palette.'+id)}}</strong></span>
        <small>{{t('appearance.palette_hint.'+id)}}</small>
      </button>
    </div>
  </section>
  <section id="setting-icon" class="appearance-block" tabindex="-1">
    <h2>{{t('appearance.icon')}}</h2>
    <div class="appearance-choices marks" role="group" :aria-label="t('appearance.icon')">
      <button v-for="id in icons" :key="id" type="button" class="card appearance-choice"
        :aria-pressed="appearance.icon===id" @click="appearance.icon=id">
        <span class="brand-sample"><BrandMark :variant="id" :size="21"/></span>
        <strong>{{t('appearance.icon.'+id)}}</strong>
        <small>{{t('appearance.icon_hint.'+id)}}</small>
      </button>
    </div>
  </section>
</template>
