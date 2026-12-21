<script setup lang="ts">
import { computed } from 'vue'
import { CircleHelp, ChevronDown } from 'lucide-vue-next'
import { copy, type Language } from './content'
import { faq } from './faq'

const props=defineProps<{language:Language}>()
const t=computed(()=>copy[props.language])
</script>

<template>
  <section id="faq" class="section wrap narrow" aria-labelledby="faq-title">
    <div class="section-heading"><CircleHelp :size="25" class="heading-icon" aria-hidden="true" /><h2 id="faq-title">{{ t.faqTitle }}</h2><p>{{ t.faqText }}</p></div>
    <details v-for="([question,answer],index) in faq[language]" :key="index" class="accordion">
      <summary>{{ question }} <ChevronDown :size="18" aria-hidden="true" /></summary>
      <div class="accordion-body"><p>{{ answer }}</p></div>
    </details>
  </section>
</template>
