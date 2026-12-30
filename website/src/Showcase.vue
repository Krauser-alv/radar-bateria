<script setup lang="ts">
import { computed, nextTick, ref } from 'vue'
import { Activity, Expand, History, LayoutGrid, Mic, Monitor, Palette, PanelLeft, Search, Settings2, SlidersHorizontal } from 'lucide-vue-next'
import { copy, type Language } from './content'
import { platformNames, type Theme } from './model'
import ImageDialog from './ImageDialog.vue'
import RadarPicture from './RadarPicture.vue'
import AppearancePreview from './AppearancePreview.vue'

const props = defineProps<{ language: Language; theme: Theme }>()
const t = computed(() => copy[props.language])
const tabs = [
  ['devices', LayoutGrid], ['health', Activity], ['history', History],
  ['overlay', Monitor], ['settings', Settings2],
] as const
const candidateIcons = [PanelLeft, Palette, Search, Mic, SlidersHorizontal]
type View = typeof tabs[number][0]
const view = ref<View>('devices')
const image = computed(() => 'windows-' + view.value)
const alt = computed(() => t.value.demo + ' · ' + t.value.showcaseViews[view.value][0] + ' · Windows · 1.3.0')
const dialog = ref<InstanceType<typeof ImageDialog>>()
function openPreview(event: MouseEvent) {
  dialog.value?.open(event.currentTarget as HTMLElement)
}

async function switchTab(event: KeyboardEvent, index: number) {
  const next = { ArrowLeft: index - 1, ArrowRight: index + 1, Home: 0, End: tabs.length - 1 }[event.key]
  if (next === undefined) return
  event.preventDefault()
  const name = tabs[(next + tabs.length) % tabs.length][0]
  view.value = name
  await nextTick()
  document.getElementById('preview-' + name)?.focus()
}
</script>

<template>
  <section id="explorar" class="section showcase-section" aria-labelledby="showcase-title">
    <div class="wrap">
      <div class="section-heading">
        <span class="eyebrow">{{ t.preview }}</span>
        <h2 id="showcase-title">{{ t.showcaseTitle }}</h2>
        <p>{{ t.showcaseText }}</p>
      </div>
      <aside class="candidate" aria-labelledby="candidate-title">
        <div class="candidate-intro">
          <h3 id="candidate-title">{{ t.candidateTitle }}</h3>
          <p>{{ t.candidateText }}</p>
          <p class="fine-print">{{ t.candidateNote }}</p>
        </div>
        <ul class="candidate-list">
          <li v-for="([title, text], index) in t.candidateItems" :key="title">
            <component :is="candidateIcons[index]" :size="19" aria-hidden="true" />
            <h4>{{ title }}</h4>
            <p>{{ text }}</p>
          </li>
        </ul>
      </aside>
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
          <span class="platform-caption">{{ view === 'overlay' ? t.hudCaption : platformNames.windows }}</span>
        </div>
        <div id="product-view" role="tabpanel" :aria-labelledby="'preview-' + view">
          <div :key="image" class="showcase-image" :class="{ 'showcase-overlay': view === 'overlay' }">
            <RadarPicture :language="language" :image="image" :alt="alt" :theme="theme" />
          </div>
          <div class="showcase-caption">
            <p>{{ t.showcaseViews[view][1] }}</p>
            <button class="button button-quiet" type="button" @click="openPreview">
              <Expand :size="17" aria-hidden="true" />{{ t.enlarge }}
            </button>
          </div>
        </div>
      </div>
      <ImageDialog ref="dialog" :label="alt" :close="t.close" :actual-size="t.actualSize" :fit-image="t.fitImage">
        <RadarPicture :language="language" :image="image" :alt="alt" :theme="theme" full-resolution />
      </ImageDialog>
      <AppearancePreview :language="language" :theme="theme" />
    </div>
  </section>
</template>
