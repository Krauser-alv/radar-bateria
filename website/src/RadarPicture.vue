<script setup lang="ts">
import { computed } from 'vue'
import { base, screenshotDirectory, type Language } from './content'
import type { Theme } from './model'

const props=defineProps<{
  language: Language
  image: string
  alt: string
  theme: Theme
  priority?: boolean
}>()
const width=computed(()=>props.priority?980:1200)
const height=computed(()=>props.priority?600:675)
const sizes=computed(()=>props.priority
  ? '(max-width: 620px) calc(100vw - 32px), (max-width: 880px) 650px, 680px'
  : '(max-width: 620px) calc(100vw - 32px), (max-width: 1264px) calc(100vw - 64px), 1200px')
const url=(mode:string)=>base+screenshotDirectory(props.language)+props.image+'-'+mode
const sources=(mode:string)=>url(mode)+'-small.webp 480w, '+url(mode)+'.webp '+width.value+'w'
const current=computed(()=>props.theme==='dark'?'dark':'light')
</script>

<template>
  <picture>
    <source v-if="theme === 'system'" media="(prefers-color-scheme: dark)" :srcset="sources('dark')" :sizes="sizes">
    <img
      :src="url(current)+'.webp'" :srcset="sources(current)" :sizes="sizes"
      :alt="alt" :width="width" :height="height"
      :loading="priority ? 'eager' : 'lazy'" :fetchpriority="priority ? 'high' : 'auto'"
      :decoding="priority?'auto':'async'"
    >
  </picture>
</template>
