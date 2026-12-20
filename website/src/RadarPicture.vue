<script setup lang="ts">
import { base } from './content'
import type { Theme } from './model'

defineProps<{
  image: string
  alt: string
  theme: Theme
  priority?: boolean
}>()
</script>

<template>
  <picture>
    <source v-if="theme === 'system'" media="(prefers-color-scheme: dark)" :srcset="base + 'images/' + image + '-dark.webp'">
    <img
      :src="base + 'images/' + image + (theme === 'dark' ? '-dark.webp' : '-light.webp')"
      :alt="alt" :width="priority ? 680 : 1200" :height="priority ? 383 : 675"
      :loading="priority ? 'eager' : 'lazy'" :fetchpriority="priority ? 'high' : 'auto'"
      decoding="async"
    >
  </picture>
</template>
