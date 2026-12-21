<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { ArrowDownToLine, ArrowUpRight, ChevronDown, Clipboard, Monitor } from 'lucide-vue-next'
import { copy, repository, type Language } from './content'
import { formatDate, formatSize, platformNames, stable, type Asset, type VisitorPlatform } from './model'
import type { DownloadPlatform } from './download-selection'

const props = defineProps<{
  language: Language; detected: VisitorPlatform | null; platform: DownloadPlatform
  assets: Asset[]; asset: Asset | null; selected: string
}>()
const emit = defineEmits<{ platform: [value: DownloadPlatform]; file: [value: string] }>()
const t = computed(() => copy[props.language])
const message = ref('')
watch(()=>props.asset?.file,()=>{message.value=''})

async function copyHash(file: Asset) {
  if (!file.sha256) return
  try {
    await navigator.clipboard.writeText(file.sha256)
    message.value = t.value.copied
  } catch {
    message.value = t.value.copyError
  }
}
</script>

<template>
  <section id="descargas" class="section wrap" aria-labelledby="download-title">
    <div class="download-layout">
      <div class="section-heading">
        <span class="eyebrow">{{ t.downloads }}</span>
        <h2 id="download-title">{{ t.downloadTitle }}</h2>
        <p>{{ t.downloadText }}</p>
        <div class="download-support">
          <p>{{ t.windowsSupport }}</p>
          <p>{{ t.linuxSupport }}</p>
          <a class="text-link" :href="repository + '/blob/main/docs/COMPATIBILIDAD.md'">{{ t.supportLink }} <ArrowUpRight :size="15" aria-hidden="true" /></a>
        </div>
      </div>
      <div class="download-panel">
        <div class="download-meta"><Monitor :size="20" aria-hidden="true" /> <span>{{ t.stable }} <strong>{{ stable.version }}</strong></span></div>
        <div class="download-fields">
          <label>
            {{ t.platform }}
            <select :value="platform" @change="emit('platform',($event.target as HTMLSelectElement).value as DownloadPlatform)">
              <option value="">{{ t.choosePlatform }}</option>
              <option v-for="(name, id) in platformNames" :key="id" :value="id">{{ name }}</option>
            </select>
          </label>
          <label v-if="assets.length">
            {{ t.format }}
            <select :value="asset?.file ?? selected" @change="emit('file',($event.target as HTMLSelectElement).value)">
              <option v-if="platform === 'linux'" value="">{{ t.chooseFormat }}</option>
              <option v-for="file in assets" :key="file.file" :value="file.file">
                {{ t.downloadFormats[file.format][0] }} · {{ file.arch }}
              </option>
            </select>
          </label>
        </div>
        <p v-if="platform && platform === detected" class="fine-print">{{ t.detected }}</p>
        <p v-else-if="detected === 'android' || detected === 'ios' || detected === 'unknown'" class="fine-print">{{ t.chooseDesktop }}</p>
        <template v-if="platform === 'linux'">
          <span class="status-label">{{ t.experimental }}</span>
          <div v-if="!asset && assets.length" class="format-options">
            <button v-for="file in assets" :key="file.file" class="format-option" type="button" @click="emit('file',file.file)">
              <strong>{{ t.downloadFormats[file.format][0] }}</strong>
              <small>{{ t.downloadFormats[file.format][1] }}</small>
              <small>{{ file.arch }} · {{ formatSize(file.bytes,language) }}</small>
            </button>
          </div>
        </template>
        <template v-if="asset">
          <p class="package-description">{{ t.downloadFormats[asset.format][1] }}</p>
          <a class="button button-primary download-action" :href="asset.url"><ArrowDownToLine :size="19" aria-hidden="true" />{{ t.download }} · {{ t.downloadFormats[asset.format][0] }}</a>
          <p class="fine-print">{{ asset.arch }} · {{ formatSize(asset.bytes, language) }} · <time :datetime="stable.date">{{ formatDate(stable.date, language) }}</time></p>
          <details v-if="asset.sha256" class="download-detail">
            <summary>{{ t.checksums }} <ChevronDown :size="16" aria-hidden="true" /></summary>
            <div class="download-detail-body">
              <code>{{ asset.sha256 }}</code>
              <button class="button button-quiet" type="button" @click="copyHash(asset)"><Clipboard :size="16" aria-hidden="true" />{{ t.copy }}</button>
              <p v-if="message" class="fine-print" role="status">{{ message }}</p>
            </div>
          </details>
          <details class="download-detail">
            <summary>{{ t.otherDownloads }} <ChevronDown :size="16" aria-hidden="true" /></summary>
            <div class="download-detail-body">
              <div v-for="file in assets" :key="file.file" class="download-row">
                <button class="text-link format-link" type="button" :aria-pressed="file.file===asset.file" @click="emit('file',file.file)">{{ t.downloadFormats[file.format][0] }}</button>
                <span>{{ file.arch }} · {{ formatSize(file.bytes, language) }}</span>
              </div>
              <p class="fine-print">{{ platform === 'windows' ? t.windowsUpdate : t.linuxUpdate }}</p>
            </div>
          </details>
        </template>
        <template v-else-if="platform !== 'linux' || !assets.length">
          <span v-if="platform === 'macos'" class="status-label">{{ t.planned }}</span>
          <p>{{ platform === 'macos' ? t.plannedNote : platform === '' ? t.chooseDesktop : t.unavailable }}</p>
        </template>
        <a class="text-link release-link" :href="stable.url">{{ t.notes }} <ArrowUpRight :size="15" aria-hidden="true" /></a>
      </div>
    </div>
  </section>
</template>
