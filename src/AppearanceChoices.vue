<template>
  <div class="appearance-choices-root" :class="{'appearance-compact':props.compact}">
    <section v-if="props.compact" class="appearance-block appearance-theme">
      <div class="appearance-choices theme-modes" role="group" :aria-label="t('ui.tema')">
        <button v-for="[value,label] in themeModes" :key="value" type="button" class="card appearance-choice compact-choice"
          :aria-pressed="profile.theme.mode===value" :aria-label="label" :title="label" @click="profile.theme.mode=value">
          <Monitor v-if="value==='system'" :size="14"/>
          <Sun v-if="value==='light'" :size="14"/>
          <Moon v-if="value==='dark'" :size="14"/>
          <strong v-if="!props.compact">{{label}}</strong>
        </button>
      </div>
    </section>
    <section class="appearance-block" :id="props.compact?null:'setting-palette'" tabindex="-1">
      <div class="appearance-choices palettes" role="group" :aria-label="t('appearance.color')">
        <button v-for="[id,swatch,base] in palettes" :key="id" type="button" class="card appearance-choice"
          :aria-pressed="appearance.palette===id" :aria-label="t('appearance.palette.'+id)" :title="t('appearance.palette.'+id)" @click="appearance.palette=id">
          <span class="appearance-choice-title">
            <i class="palette-swatch" :style="{'--sample':swatch,'--sample-base':base}"/>
            <strong v-if="!props.compact">{{t('appearance.palette.'+id)}}</strong>
          </span>
          <small v-if="!props.compact">{{t('appearance.palette_hint.'+id)}}</small>
        </button>
      </div>
    </section>
    <section class="appearance-block" :id="props.compact?null:'setting-icon'" tabindex="-1">
      <div class="appearance-choices marks" role="group" :aria-label="t('appearance.icon')">
        <button v-for="id in icons" :key="id" type="button" class="card appearance-choice"
          :aria-pressed="appearance.icon===id" :aria-label="t('appearance.icon.'+id)" :title="t('appearance.icon.'+id)" @click="appearance.icon=id">
          <span class="brand-sample"><BrandMark :variant="id" :size="props.compact?17:21"/></span>
          <strong v-if="!props.compact">{{t('appearance.icon.'+id)}}</strong>
          <small v-if="!props.compact">{{t('appearance.icon_hint.'+id)}}</small>
        </button>
      </div>
    </section>
    <section v-if="props.compact" class="appearance-block appearance-surface">
      <div class="appearance-choices surface-modes" role="group" :aria-label="t('appearance.material')">
        <button type="button" class="card appearance-choice compact-choice" :aria-pressed="appearance.surface==='solid'" @click="appearance.surface='solid'">
          <strong>{{t('appearance.solid')}}</strong>
        </button>
        <button type="button" class="card appearance-choice compact-choice" :aria-pressed="appearance.surface==='glass'" @click="appearance.surface='glass'">
          <strong>{{t('appearance.glass')}}</strong>
        </button>
      </div>
      <label v-if="appearance.surface==='glass'" class="surface-range compact-range">
        <input v-model.number="appearance.glass_intensity" type="range" min="0" max="100" :aria-label="t('appearance.intensity')" :aria-valuetext="appearance.glass_intensity+' %'"/>
        <output>{{appearance.glass_intensity}} %</output>
      </label>
    </section>
  </div>
</template>

<script setup>
import BrandMark from './BrandMark.vue'
import {t} from './i18n.js'
import {computed} from 'vue'
import {Monitor,Sun,Moon} from 'lucide-vue-next'
const appearance=defineModel({type:Object,required:true})
const profile=defineModel('profile',{type:Object,default:()=>null})
const props=defineProps({compact:Boolean})
const palettes=[['titanium','#e5e9ef','#0b0d10'],['blue','#3b82f6','#151d2b'],['violet','#947af6','#191927']]
const icons=['bolt','rings','sweep','hex']
const themeModes=computed(()=>[['system',t('ui.sistema')],['light',t('ui.claro')],['dark',t('ui.oscuro')]])
</script>
