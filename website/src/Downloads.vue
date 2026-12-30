<script setup lang="ts">
import { computed } from 'vue'
import { ArrowUpRight, Laptop, Monitor } from 'lucide-vue-next'
import { copy, repository, type Language } from './content'
import { formatDate, localPreview, platformNames, stable, type Asset, type VisitorPlatform } from './model'
import { packagesFor, type DownloadPlatform } from './download-selection'
import DownloadCard from './DownloadCard.vue'

const props = defineProps<{
  language: Language; detected: VisitorPlatform | null; platform: DownloadPlatform
  assets: Asset[]
}>()
const emit = defineEmits<{ platform: [value: DownloadPlatform] }>()
const t = computed(() => copy[props.language])
const groups = computed(() => (['windows', 'linux'] as const)
  .filter(platform => !props.platform || props.platform === platform)
  .map(platform => {
    const files = packagesFor(props.assets, platform)
    const architectures = [...new Set(files.map(file => file.arch.replace('_', '-')))]
    return { platform, files, architectures }
  })
  .filter(group => group.files.length))
const icons = { windows: Monitor, linux: Laptop }
</script>

<template>
  <section id="descargas" class="section wrap" aria-labelledby="download-title">
    <div class="download-layout">
      <div class="download-intro">
        <div class="section-heading">
          <span class="eyebrow">{{ t.downloads }}</span>
          <h2 id="download-title">{{ t.downloadTitle }}</h2>
          <p>{{ t.downloadText }}</p>
        </div>
        <div class="download-support">
          <p>{{ t.windowsSupport }}</p>
          <p>{{ t.linuxSupport }}</p>
          <a class="text-link" :href="repository + '/blob/main/docs/COMPATIBILIDAD.md'">{{ t.supportLink }} <ArrowUpRight :size="15" aria-hidden="true" /></a>
        </div>
      </div>
      <div class="download-panel">
        <div class="download-header">
          <div>
            <div class="download-meta"><Monitor :size="20" aria-hidden="true" />
              <span>{{ localPreview ? t.localCatalog : t.stable }} <strong>{{ stable.version }}</strong></span>
            </div>
            <p class="fine-print">{{ localPreview ? t.localCatalogNote : t.freeDownload }}</p>
          </div>
          <div class="download-fields">
            <label>
              {{ t.platform }}
              <select :value="platform" @change="emit('platform', ($event.target as HTMLSelectElement).value as DownloadPlatform)">
                <option value="">{{ t.choosePlatform }}</option>
                <option v-for="(name, id) in platformNames" :key="id" :value="id">{{ name }}</option>
              </select>
            </label>
            <p v-if="platform && platform === detected" class="fine-print">{{ t.detected }}</p>
          </div>
        </div>
        <div v-if="groups.length" class="download-groups" :class="{ 'download-single': groups.length === 1 }">
          <section v-for="group in groups" :key="group.platform" class="download-group" :aria-labelledby="'download-' + group.platform">
            <div class="download-group-heading">
              <component :is="icons[group.platform]" :size="24" aria-hidden="true" />
              <div>
                <h3 :id="'download-' + group.platform">{{ platformNames[group.platform] }} <small>{{ group.architectures.join(' · ') }}</small></h3>
                <p>{{ group.platform === 'windows' ? t.windowsGroup : t.linuxGroup }}</p>
              </div>
            </div>
            <div class="download-packages">
              <DownloadCard v-for="file in group.files" :key="file.file" :language="language" :asset="file" />
            </div>
          </section>
        </div>
        <div v-else class="download-empty">
          <Laptop :size="28" aria-hidden="true" />
          <h3>{{ platform === 'macos' ? 'macOS' : t.downloads }}</h3>
          <p>{{ platform === 'macos' ? t.plannedNote : t.unavailable }}</p>
          <button v-if="platform" class="button button-quiet" type="button" @click="emit('platform', '')">{{ t.choosePlatform }}</button>
        </div>
        <div class="download-footer">
          <p class="fine-print">{{ localPreview ? t.localProvider : t.downloadProvider }} <template v-if="!localPreview"> · <time :datetime="stable.date">{{ formatDate(stable.date, language) }}</time></template></p>
          <a v-if="!localPreview" class="text-link release-link" :href="stable.url">{{ t.notes }} <ArrowUpRight :size="15" aria-hidden="true" /></a>
        </div>
      </div>
    </div>
  </section>
</template>
