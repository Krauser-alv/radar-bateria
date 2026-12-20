<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { ArrowDownToLine, ArrowUpRight, ChevronDown, Clipboard, Monitor } from 'lucide-vue-next'
import { copy, repository, type Language } from './content'
import { formatDate, formatSize, packages, platformNames, stable, type Asset, type Platform, type VisitorPlatform } from './model'

const props = defineProps<{ language: Language; detected: VisitorPlatform | null }>()
const t = computed(() => copy[props.language])
const platform = ref<Platform>('windows')
const picked = ref(false)
const selected = ref('')
const message = ref('')
const assets = computed(() => packages(platform.value))
const asset = computed(() => assets.value.find(file => file.file === selected.value) ?? assets.value[0])

watch(() => props.detected, value => {
  if (!picked.value && (value === 'windows' || value === 'linux' || value === 'macos')) platform.value = value
})
watch(platform, () => { selected.value = ''; message.value = '' })
watch(selected, () => { message.value = '' })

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
            <select v-model="platform" @change="picked = true">
              <option v-for="(name, id) in platformNames" :key="id" :value="id">{{ name }}</option>
            </select>
          </label>
          <label v-if="asset">
            {{ t.format }}
            <select :value="asset.file" @change="selected = ($event.target as HTMLSelectElement).value">
              <option v-for="file in assets" :key="file.file" :value="file.file">
                {{ t.downloadFormats[file.format][0] }} · {{ file.arch }}
              </option>
            </select>
          </label>
        </div>
        <p v-if="platform === detected" class="fine-print">{{ t.detected }}</p>
        <p v-else-if="detected === 'android' || detected === 'ios' || detected === 'unknown'" class="fine-print">{{ t.chooseDesktop }}</p>
        <template v-if="asset">
          <p class="package-description">{{ t.downloadFormats[asset.format][1] }}
            <span v-if="platform === 'linux'" class="status-label">{{ t.experimental }}</span>
          </p>
          <a class="button button-primary download-action" :href="asset.url"><ArrowDownToLine :size="19" aria-hidden="true" />{{ t.downloadFor }} {{ platformNames[platform] }}</a>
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
                <a :href="file.url">{{ t.downloadFormats[file.format][0] }}</a>
                <span>{{ file.arch }} · {{ formatSize(file.bytes, language) }}</span>
              </div>
              <p class="fine-print">{{ platform === 'windows' ? t.windowsUpdate : t.linuxUpdate }}</p>
            </div>
          </details>
        </template>
        <template v-else>
          <span v-if="platform === 'macos'" class="status-label">{{ t.planned }}</span>
          <p>{{ platform === 'macos' ? t.plannedNote : t.unavailable }}</p>
        </template>
        <a class="text-link release-link" :href="stable.url">{{ t.notes }} <ArrowUpRight :size="15" aria-hidden="true" /></a>
      </div>
    </div>
  </section>
</template>
