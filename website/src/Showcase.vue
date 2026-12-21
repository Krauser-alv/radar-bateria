<script setup lang="ts">
import { computed, nextTick, ref } from 'vue'
import { Activity, Expand, History, LayoutGrid, Monitor, Settings2, X } from 'lucide-vue-next'
import { base, screenshotDirectory, copy, type Language } from './content'
import { platformNames, type Theme } from './model'
import RadarPicture from './RadarPicture.vue'

const props = defineProps<{ language: Language; theme: Theme }>()
const t = computed(() => copy[props.language])
const tabs = [
  ['devices', LayoutGrid], ['health', Activity], ['history', History],
  ['overlay', Monitor], ['settings', Settings2],
] as const
type View = typeof tabs[number][0]
const view = ref<View>('devices')
const platform = ref<'windows' | 'linux'>('windows')
const visiblePlatform = computed(() => view.value === 'overlay' ? 'windows' : platform.value)
const image = computed(() => `${visiblePlatform.value}-${view.value}`)
const alt = computed(() => `${t.value.demo} · ${t.value.showcaseViews[view.value][0]} · ${platformNames[visiblePlatform.value]}`)
const dialog = ref<HTMLDialogElement>()
const expanded = ref(false)
const enlarge = ref<HTMLButtonElement>()

async function openPreview() {
  expanded.value = true
  await nextTick()
  dialog.value?.showModal()
}

function closePreview() {
  expanded.value = false
  enlarge.value?.focus()
}

async function switchTab(event: KeyboardEvent, index: number) {
  const next = { ArrowLeft: index - 1, ArrowRight: index + 1, Home: 0, End: tabs.length - 1 }[event.key]
  if (next === undefined) return
  event.preventDefault()
  const name = tabs[(next + tabs.length) % tabs.length][0]
  view.value = name
  await nextTick()
  document.getElementById(`preview-${name}`)?.focus()
}
</script>

<template>
  <section id="explorar" class="section wrap" aria-labelledby="showcase-title">
    <div class="section-heading">
      <span class="eyebrow">{{ t.preview }}</span>
      <h2 id="showcase-title">{{ t.showcaseTitle }}</h2>
      <p>{{ t.showcaseText }}</p>
    </div>
    <div class="showcase">
      <div class="showcase-controls">
        <div class="showcase-tabs" role="tablist" :aria-label="t.preview">
          <button
            v-for="([id, Icon], index) in tabs" :id="'preview-' + id" :key="id" type="button"
            role="tab" aria-controls="product-view" :aria-selected="view === id"
            :tabindex="view === id ? 0 : -1" @click="view = id" @keydown="switchTab($event, index)"
          >
            <component :is="Icon" :size="17" aria-hidden="true" />{{ t.showcaseViews[id][0] }}
          </button>
        </div>
        <fieldset v-if="view !== 'overlay'" class="screens-platform">
          <legend class="sr-only">{{ t.platform }}</legend>
          <button v-for="option in (['windows', 'linux'] as const)" :key="option" type="button"
            :aria-pressed="platform === option" @click="platform = option">{{ platformNames[option] }}</button>
        </fieldset>
        <span v-else class="platform-caption">{{ t.hudCaption }}</span>
      </div>
      <div id="product-view" role="tabpanel" :aria-labelledby="'preview-' + view">
        <div :key="image" class="showcase-image" :class="{ 'showcase-overlay': view === 'overlay' }">
          <img v-if="view === 'overlay'" :src="base + screenshotDirectory(language) + 'windows-overlay.webp'" :alt="t.hudAlt" width="282" height="160" loading="lazy">
          <RadarPicture :language="language" v-else :image="image" :alt="alt" :theme="theme" />
        </div>
        <div class="showcase-caption">
          <div><p>{{ t.showcaseViews[view][1] }}</p></div>
          <button ref="enlarge" class="button button-quiet" type="button" @click="openPreview">
            <Expand :size="17" aria-hidden="true" />{{ t.enlarge }}
          </button>
        </div>
      </div>
    </div>
    <dialog ref="dialog" class="image-dialog" :aria-label="alt" @close="closePreview" @click.self="dialog?.close()">
      <template v-if="expanded">
        <button class="icon-button dialog-close" type="button" autofocus :aria-label="t.close" @click="dialog?.close()">
          <X :size="22" aria-hidden="true" />
        </button>
        <img v-if="view === 'overlay'" :src="base + screenshotDirectory(language) + 'windows-overlay.webp'" :alt="t.hudAlt" width="282" height="160">
        <RadarPicture :language="language" v-else :image="image" :alt="alt" :theme="theme" />
      </template>
    </dialog>
  </section>
</template>
