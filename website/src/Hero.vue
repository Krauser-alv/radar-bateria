<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { ArrowDownToLine, ArrowUpRight, BatteryMedium, Github } from 'lucide-vue-next'
import { base, copy, repository, type Language } from './content'
import { stable, type Asset, type Theme } from './model'
import type { DownloadPlatform } from './download-selection'
import RadarPicture from './RadarPicture.vue'

const props=defineProps<{language:Language;theme:Theme;asset:Asset|null;platform:DownloadPlatform}>()
const t=computed(()=>copy[props.language])
const radar=ref<HTMLElement>()
const radarActive=ref(false)
let observer: IntersectionObserver | undefined
const downloadLabel=computed(()=>{
  if(props.asset?.format==='setup') return t.value.downloadFor+' Windows'
  if(props.asset) return t.value.download+' · '+t.value.downloadFormats[props.asset.format][0]
  return props.platform==='linux'?t.value.chooseLinuxFormat:t.value.download
})
onMounted(()=>{
  if(radar.value && 'IntersectionObserver' in window) {
    observer=new IntersectionObserver(([entry])=>{radarActive.value=entry.isIntersecting},{threshold:.05})
    observer.observe(radar.value)
  }
})
onUnmounted(()=>observer?.disconnect())
</script>

<template>
<section id="inicio" class="hero" aria-labelledby="hero-title">
      <div class="hero-grid wrap">
        <div class="hero-content">
          <a class="release-badge" href="#versiones"><i aria-hidden="true"></i> {{ t.stable }} <strong>{{ stable.version }}</strong><ArrowUpRight :size="14" aria-hidden="true" /></a>
          <h1 id="hero-title">{{ t.heroFirst }}<span>{{ t.heroSecond }}</span></h1>
          <p class="hero-description">{{ t.heroDescription }}</p>
          <div class="hero-actions">
            <a class="button button-primary" :href="asset?.url ?? '#descargas'" :title="asset?.file">
              <ArrowDownToLine :size="19" aria-hidden="true" />
              {{ downloadLabel }}
            </a>
            <a class="button button-quiet" :href="repository"><Github :size="18" aria-hidden="true" />{{ t.source }}</a>
          </div>
          <p class="hero-meta">{{ t.heroMeta }}<small v-if="language==='en'">{{ t.screenshotLanguage }}</small></p>
        </div>
        <div ref="radar" class="hero-product" :class="{ 'radar-active': radarActive }">
          <svg class="radar-art" viewBox="0 0 620 620" fill="none" aria-hidden="true">
            <circle cx="310" cy="310" r="290" /><circle cx="310" cy="310" r="243" />
            <circle cx="310" cy="310" r="196" /><circle cx="310" cy="310" r="149" />
            <circle cx="310" cy="310" r="102" />
            <path d="M20 310h580M310 20v580M105 105l410 410m0-410L105 515" stroke-dasharray="2 7" />
            <g class="radar-sweep"><path d="M310 310V20A290 290 0 0 1 515 105L310 310Z" /></g>
            <circle class="radar-dot" cx="98" cy="192" r="4" /><circle class="radar-dot secondary-dot" cx="516" cy="116" r="4" />
            <circle class="radar-dot" cx="528" cy="495" r="3" />
          </svg>
          <div class="product-beacon" aria-hidden="true"><BatteryMedium :size="19" /></div>
          <a class="hero-window" href="#explorar" :aria-label="t.preview">
            <RadarPicture image="hero" :alt="t.heroAlt" :theme="theme" priority />
          </a>
          <a class="hero-overlay" href="#explorar" :aria-label="t.hudCaption">
            <img :src="base + 'images-1.2.0/windows-overlay.webp'" :alt="t.hudAlt" width="282" height="160" decoding="async">
            <span><span class="live-dot" aria-hidden="true"></span>{{ t.hudCaption }}</span>
          </a>
        </div>
      </div>
    </section>
</template>
