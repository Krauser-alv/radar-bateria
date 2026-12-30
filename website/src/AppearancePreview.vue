<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, shallowRef, watch } from 'vue'
import { Expand, Moon, Sun } from 'lucide-vue-next'
import {
  base, copy, previewAvailability, previewModes, previewPalettes, screenshotDirectory,
  type Language, type PreviewPalette, type ScreenshotMode,
} from './content'
import type { Theme } from './model'
import ImageDialog from './ImageDialog.vue'

const props = defineProps<{ language: Language; theme: Theme }>()
const t = computed(() => copy[props.language])

const selectedPalette = ref<PreviewPalette>(previewPalettes[0])
const explicitMode = ref<ScreenshotMode | null>(null)
const systemDark = ref(false)
let media: MediaQueryList | undefined
const updateSystem = (event?: MediaQueryListEvent) => {
  systemDark.value = event ? event.matches : Boolean(media?.matches)
}

const visiblePalettes = computed(() =>
  previewPalettes.filter(palette => (previewAvailability[props.language][palette]?.length ?? 0) > 0))
const effectivePalette = computed<PreviewPalette>(() => {
  const palettes = visiblePalettes.value
  return palettes.includes(selectedPalette.value) ? selectedPalette.value : palettes[0] ?? previewPalettes[0]
})
const availableModes = computed(() => previewAvailability[props.language][effectivePalette.value] ?? [])
const visibleModes = computed(() => previewModes.filter(mode => availableModes.value.includes(mode)))
const siteMode = computed<ScreenshotMode>(() =>
  props.theme === 'system' ? (systemDark.value ? 'dark' : 'light') : props.theme)
const requestedMode = computed<ScreenshotMode>(() => explicitMode.value ?? siteMode.value)
const effectiveMode = computed<ScreenshotMode>(() =>
  availableModes.value.includes(requestedMode.value) ? requestedMode.value : availableModes.value[0] ?? requestedMode.value)

interface Picture {
  id: number
  key: string
  language: Language
  palette: PreviewPalette
  mode: ScreenshotMode
  src: string
  srcset: string
  alt: string
}
let sequence = 0
function picture(palette: PreviewPalette, mode: ScreenshotMode): Picture {
  const language = props.language
  const root = base + screenshotDirectory(language) + 'windows-devices-' + palette + '-' + mode
  const text = copy[language]
  return {
    id: ++sequence,
    key: language + '|' + palette + '|' + mode,
    language, palette, mode,
    src: root + '.webp',
    srcset: root + '-small.webp 480w, ' + root + '.webp 1200w',
    alt: text.demo + ' · 1.3.0 · ' + text.showcaseViews.devices[0] + ' · ' + text.paletteNames[palette] + ' · ' + text[mode],
  }
}

const shown = shallowRef<Picture>(picture(effectivePalette.value, effectiveMode.value))
const pending = shallowRef<Picture | null>(null)
const stage = ref<HTMLElement>()
const ready = ref(false)
const failed = ref(false)
const targetKey = computed(() => props.language + '|' + effectivePalette.value + '|' + effectiveMode.value)
const pictures = computed(() => pending.value ? [shown.value, pending.value] : [shown.value])
const loading = computed(() => pending.value !== null)
const status = computed(() => {
  const image = shown.value
  const language = image.language !== props.language ? ' · ' + (image.language === 'es' ? 'Español' : 'English') : ''
  return t.value.appearanceStatus + ': ' + t.value.paletteNames[image.palette] + ' · ' + t.value[image.mode] + ' · ' + t.value.showcaseViews.devices[0] + language
})
const missing = computed(() => {
  const items: string[] = []
  for (const palette of previewPalettes) {
    const modes = previewAvailability[props.language][palette] ?? []
    for (const mode of previewModes) if (!modes.includes(mode)) items.push(t.value.paletteNames[palette] + ' · ' + t.value[mode])
  }
  return items
})
const sizes = '(max-width: 620px) calc(100vw - 32px), (max-width: 1264px) calc(100vw - 64px), 1200px'

function requestPicture(force = false) {
  failed.value = false
  if (!force && targetKey.value === shown.value.key && ready.value) {
    pending.value = null
    return
  }
  pending.value = picture(effectivePalette.value, effectiveMode.value)
}

watch(targetKey, () => requestPicture(), { flush: 'sync' })

function selectPalette(palette: PreviewPalette) {
  if (explicitMode.value === null) explicitMode.value = effectiveMode.value
  selectedPalette.value = palette
}
function selectMode(mode: ScreenshotMode) {
  explicitMode.value = mode
}

async function imageLoaded(item: Picture, image: HTMLImageElement) {
  try {
    await image.decode()
  } catch {
    imageFailed(item)
    return
  }
  if (pending.value?.id === item.id && item.key === targetKey.value) {
    shown.value = item
    pending.value = null
    ready.value = true
    failed.value = false
  } else if (shown.value.id === item.id) {
    ready.value = true
  }
}
function imageFailed(item: Picture) {
  if (pending.value?.id === item.id && item.key === targetKey.value) {
    pending.value = null
    failed.value = true
  } else if (shown.value.id === item.id) {
    ready.value = false
    if (!pending.value) failed.value = true
  }
}

const dialog = ref<InstanceType<typeof ImageDialog>>()
const expandedPicture = shallowRef<Picture>()
function openPreview(event: MouseEvent) {
  expandedPicture.value = shown.value
  dialog.value?.open(event.currentTarget as HTMLElement)
}

onMounted(() => {
  const initialImage = stage.value?.querySelector<HTMLImageElement>('.appearance-image')
  if (initialImage?.complete) {
    if (initialImage.naturalWidth) void imageLoaded(shown.value, initialImage)
    else imageFailed(shown.value)
  }
  media = window.matchMedia('(prefers-color-scheme: dark)')
  updateSystem()
  media.addEventListener('change', updateSystem)
})
onUnmounted(() => media?.removeEventListener('change', updateSystem))
</script>

<template>
  <section class="appearance" aria-labelledby="appearance-title">
    <div class="appearance-head">
      <div class="appearance-copy">
        <h3 id="appearance-title">{{ t.appearanceTitle }}</h3>
        <p>{{ t.appearanceText }}</p>
      </div>
      <p class="appearance-view">{{ t.appearanceOnlyDevices }}</p>
    </div>
    <div class="appearance-controls">
      <fieldset class="appearance-group">
        <legend>{{ t.appearancePalette }}</legend>
        <div class="palette-options">
          <label v-for="palette in visiblePalettes" :key="palette" class="palette-option" :class="{ selected: effectivePalette === palette }">
            <input
              type="radio" name="preview-palette" :value="palette" :checked="effectivePalette === palette"
              @click="selectPalette(palette)"
            >
            <span class="palette-swatch" :data-palette="palette" aria-hidden="true"></span>
            <span>{{ t.paletteNames[palette] }}</span>
          </label>
        </div>
      </fieldset>
      <fieldset class="appearance-group">
        <legend>{{ t.appearanceTheme }}</legend>
        <div class="mode-options">
          <label v-for="mode in visibleModes" :key="mode" class="mode-option" :class="{ selected: effectiveMode === mode }">
            <input
              type="radio" name="preview-mode" :value="mode" :checked="effectiveMode === mode"
              @click="selectMode(mode)"
            >
            <Sun v-if="mode === 'light'" :size="16" aria-hidden="true" /><Moon v-else :size="16" aria-hidden="true" />
            <span>{{ t[mode] }}</span>
          </label>
        </div>
      </fieldset>
    </div>
    <div ref="stage" class="appearance-stage" :aria-busy="loading">
      <img
        v-for="item in pictures" :key="item.id" class="appearance-image"
        :class="{ 'appearance-pending': item.id !== shown.id }"
        :src="item.src" :srcset="item.srcset" :sizes="sizes"
        :alt="item.alt" :lang="item.language" :aria-hidden="item.id !== shown.id"
        width="1200" height="900" :loading="item.id === shown.id && !ready ? 'lazy' : 'eager'" decoding="async"
        @load="imageLoaded(item, $event.currentTarget as HTMLImageElement)" @error="imageFailed(item)"
      >
    </div>
    <div class="appearance-caption">
      <p class="appearance-status" role="status" aria-live="polite">
        {{ ready ? status : (failed ? t.appearanceUnavailable : t.appearanceLoading) }}
        <span v-if="loading && ready" class="fine-print"> · {{ t.appearanceLoading }}</span>
      </p>
      <button class="button button-quiet" type="button" :disabled="!ready" @click="openPreview">
        <Expand :size="17" aria-hidden="true" />{{ t.enlarge }}
      </button>
    </div>
    <p v-if="missing.length" class="fine-print appearance-missing">{{ t.appearancePending }}{{ missing.join(', ') }}.</p>
    <div v-if="failed" class="appearance-error">
      <p class="fine-print" role="alert">{{ ready ? t.appearanceError : t.appearanceUnavailable }}</p>
      <button class="button button-quiet" type="button" @click="requestPicture(true)">{{ t.retry }}</button>
    </div>
    <ImageDialog ref="dialog" :label="expandedPicture?.alt ?? t.enlarge" :close="t.close" :actual-size="t.actualSize" :fit-image="t.fitImage">
      <img v-if="expandedPicture" :src="expandedPicture.src" :alt="expandedPicture.alt" :lang="expandedPicture.language" width="1200" height="900">
    </ImageDialog>
  </section>
</template>
