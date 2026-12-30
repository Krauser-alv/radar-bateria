<script setup lang="ts">
import { computed } from 'vue'
import { ArrowDownToLine, ArrowRight, ArrowUpRight, Github } from 'lucide-vue-next'
import { copy, repository, type Language } from './content'
import { localPreview, stable, type Asset, type Theme } from './model'
import type { DownloadPlatform } from './download-selection'
import RadarPicture from './RadarPicture.vue'

const props=defineProps<{language:Language;theme:Theme;asset:Asset|null;platform:DownloadPlatform}>()
const t=computed(()=>copy[props.language])
const downloadLabel=computed(()=>{
  if(props.asset?.format==='setup') return t.value.downloadFor+' Windows'
  if(props.asset) return t.value.download+' · '+t.value.downloadFormats[props.asset.format][0]
  return props.platform==='linux'?t.value.downloadFor+' Linux':t.value.download
})
</script>

<template>
  <section id="inicio" class="hero" aria-labelledby="hero-title">
    <div class="hero-grid wrap">
      <div class="hero-content">
        <a class="release-badge" href="#versiones"><i aria-hidden="true"></i> {{ localPreview ? 'Radar' : t.stable }} <strong>{{ stable.version }}</strong><ArrowUpRight :size="14" aria-hidden="true" /></a>
        <h1 id="hero-title">{{ t.heroFirst }}<span class="battery-highlight">{{ t.heroHighlight }}</span>{{ t.heroSecond }}</h1>
        <p class="hero-description">{{ t.heroDescription }}</p>
        <div class="hero-actions">
          <a class="button button-primary" :href="asset?.url ?? '#descargas'" :title="asset?.file">
            <ArrowDownToLine :size="19" aria-hidden="true" />
            {{ downloadLabel }}
          </a>
          <a class="button button-quiet" href="#descargas">{{ t.chooseOther }} <ArrowRight :size="17" aria-hidden="true" /></a>
        </div>
        <p class="hero-meta">{{ t.heroMeta }} · <a class="text-link hero-source" :href="repository"><Github :size="15" aria-hidden="true" />{{ t.source }}</a></p>
      </div>
      <div class="hero-product">
        <p class="hero-shot-note">{{ t.heroShotLabel }}</p>
        <a class="hero-window" href="#explorar" :aria-label="t.preview">
          <RadarPicture :language="language" image="hero" :alt="t.heroAlt" :theme="theme" priority />
        </a>
        <a class="hero-overlay" href="#explorar" :aria-label="t.hudCaption">
          <RadarPicture :language="language" image="windows-overlay" :alt="t.hudAlt" :theme="theme" />
          <span><span class="live-dot" aria-hidden="true"></span>{{ t.hudCaption }}</span>
        </a>
      </div>
    </div>
  </section>
</template>
