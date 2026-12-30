<script setup lang="ts">
import { computed, ref } from 'vue'
import { ArrowDownToLine, Archive, ChevronDown, Clipboard, Disc3, FileArchive, Monitor, Package, PackageOpen } from 'lucide-vue-next'
import { copy, type Language } from './content'
import { formatSize, type Asset } from './model'

const props = defineProps<{ language: Language; asset: Asset }>()
const t = computed(() => copy[props.language])
const icons = { setup: Monitor, 'portable-exe': PackageOpen, 'portable-zip': FileArchive, deb: Package, rpm: Archive, appimage: Disc3 }
const recommended = computed(() => props.asset.platform === 'windows' && props.asset.format === 'setup')
const message = ref('')

async function copyHash() {
  if (!props.asset.sha256) return
  try {
    await navigator.clipboard.writeText(props.asset.sha256)
    message.value = t.value.copied
  } catch {
    message.value = t.value.copyError
  }
}
</script>

<template>
  <article class="package-card" :class="{ 'package-recommended': recommended }">
    <div class="package-heading">
      <span class="package-icon"><component :is="icons[asset.format]" :size="22" aria-hidden="true" /></span>
      <div class="package-title">
        <h4>{{ t.downloadFormats[asset.format][0] }}</h4>
        <span v-if="recommended" class="package-badge">{{ t.recommended }}</span>
      </div>
    </div>
    <p class="package-description">{{ t.downloadFormats[asset.format][1] }}</p>
    <div class="package-actions">
      <span v-if="asset.bytes > 0" class="package-size">{{ formatSize(asset.bytes, language) }}</span>
      <a class="button download-action" :class="recommended ? 'button-primary' : 'button-quiet'" :href="asset.url"
        :aria-label="t.download + ' · ' + t.downloadFormats[asset.format][0]" :title="asset.file">
        <ArrowDownToLine :size="17" aria-hidden="true" />{{ t.download }}
      </a>
    </div>
    <details v-if="asset.sha256" class="download-detail">
      <summary>{{ t.checksums }} <ChevronDown :size="15" aria-hidden="true" /></summary>
      <div class="download-detail-body">
        <span class="fine-print">SHA-256</span>
        <code>{{ asset.sha256 }}</code>
        <button class="button button-quiet" type="button" @click="copyHash"><Clipboard :size="16" aria-hidden="true" />{{ t.copy }}</button>
        <p v-if="message" class="fine-print" role="status">{{ message }}</p>
      </div>
    </details>
  </article>
</template>
