<script setup lang="ts">
import { computed } from 'vue'
import { base, copy, type Language } from './content'
import { save, type Theme } from './model'
import ThemeToggle from './ThemeToggle.vue'

const props=defineProps<{ language: Language; theme: Theme; compact?: boolean }>()
const emit=defineEmits<{ theme: [value: Theme] }>()
const t=computed(()=>copy[props.language])

function setLanguage(event:MouseEvent,language:Language) {
  if(event.ctrlKey||event.metaKey||event.altKey||event.shiftKey)return
  save('radar-language',language)
  if(location.hash){
    event.preventDefault()
    location.assign(base+language+'/'+location.hash)
  }
}
function selectLanguage(event:Event) {
  const language=(event.target as HTMLSelectElement).value as Language
  save('radar-language',language)
  location.assign(base+language+'/'+location.hash)
}
</script>

<template>
  <div v-if="compact" class="header-preferences">
    <div class="language-switch" role="group" :aria-label="t.language">
      <a v-for="lang in (['es','en'] as const)" :key="lang" :href="base+lang+'/'"
        :lang="lang" :hreflang="lang" :aria-current="language===lang?'page':undefined"
        :aria-label="lang==='es'?'ES · Español':'EN · English'" @click="setLanguage($event,lang)">
        {{ lang.toUpperCase() }}
      </a>
    </div>
    <ThemeToggle :theme="theme" :language="language" compact @change="emit('theme',$event)" />
  </div>
  <div v-else class="footer-preferences">
    <label>{{ t.language }}
      <select :value="language" @change="selectLanguage">
        <option value="es">Español</option><option value="en">English</option>
      </select>
    </label>
    <div class="footer-theme">
      <span>{{ t.theme }}</span>
      <ThemeToggle :theme="theme" :language="language" @change="emit('theme',$event)" />
    </div>
  </div>
</template>
