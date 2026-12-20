<script setup lang="ts">
import { computed } from 'vue'
import { CircleHelp, ChevronDown } from 'lucide-vue-next'
import { copy, type Language } from './content'
import { faq } from './faq'

const props=defineProps<{language:Language}>()
const t=computed(()=>copy[props.language])
const groups=[
  { name:['General','General'], indices:[0,1,12,20,21] },
  { name:['Dispositivos','Devices'], indices:[3,4,5,6] },
  { name:['Salud y autonomía','Health and runtime'], indices:[7,8,9,18] },
  { name:['Instalación','Installation'], indices:[13,14,19] },
  { name:['Privacidad','Privacy'], indices:[10,11] },
  { name:['Compatibilidad','Compatibility'], indices:[2,15,16,17] },
]
</script>

<template>
  <section id="faq" class="section wrap narrow" aria-labelledby="faq-title">
    <div class="section-heading"><CircleHelp :size="25" class="heading-icon" aria-hidden="true" /><h2 id="faq-title">{{ t.faqTitle }}</h2><p>{{ t.faqText }}</p></div>
    <div v-for="group in groups" :key="group.name[0]" class="faq-group">
      <h3>{{ group.name[language==='es'?0:1] }}</h3>
      <details v-for="index in group.indices" :key="index" class="accordion">
        <summary>{{ faq[language][index][0] }} <ChevronDown :size="18" aria-hidden="true" /></summary>
        <div class="accordion-body"><p>{{ faq[language][index][1] }}</p></div>
      </details>
    </div>
  </section>
</template>
