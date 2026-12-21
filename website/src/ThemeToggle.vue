<script setup lang="ts">
import { computed } from 'vue'
import { Monitor, Moon, Sun } from 'lucide-vue-next'
import { copy, type Language } from './content'
import type { Theme } from './model'

const props = defineProps<{ theme: Theme; language: Language; compact?: boolean }>()
const emit = defineEmits<{ change: [theme: Theme] }>()
const themes: Theme[] = ['system', 'dark', 'light']
const icons = { system: Monitor, dark: Moon, light: Sun }
const t = computed(() => copy[props.language])
const nextTheme = computed(() => themes[(themes.indexOf(props.theme) + 1) % themes.length])
const description = computed(() => t.value.theme + ' · ' + t.value[props.theme]
  + ' · ' + t.value.themeNext + ' ' + t.value[nextTheme.value])
</script>

<template>
  <button
    type="button" class="theme-toggle" :class="compact ? 'icon-button' : 'theme-toggle-labeled'"
    :data-mode="theme" :aria-label="description" :title="description"
    @click="emit('change', nextTheme)"
  >
    <component :is="icons[theme]" :size="compact ? 19 : 17" :stroke-width="1.85" aria-hidden="true" />
    <span v-if="!compact">{{ t[theme] }}</span>
  </button>
</template>
