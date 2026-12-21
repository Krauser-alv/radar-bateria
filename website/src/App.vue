<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import {
  Activity, ArrowDown, ArrowRight, ArrowUpRight, BatteryMedium, Bell,
  Code2, Cpu, Database, Gamepad2, Github, HardDrive, History,
  Laptop, Menu, Monitor, ShieldCheck, SlidersHorizontal, UserRound, X,
} from 'lucide-vue-next'
import { base, copy, docs, repository, screenshotDirectory, locale, type Language } from './content'
import { save, stored, visitorPlatform, type Theme } from './model'
import Downloads from './Downloads.vue'
import Hero from './Hero.vue'
import Showcase from './Showcase.vue'
import Preferences from './Preferences.vue'
import ReleaseHistory from './ReleaseHistory.vue'
import FrequentlyAsked from './FrequentlyAsked.vue'
import PlatformComparison from './PlatformComparison.vue'
import { useDownloads } from './useDownloads'

const props = defineProps<{ language: Language; preferred?: Language }>()
const language = ref(props.language)
const t = computed(() => copy[language.value])
function applyLanguage(next: Language) {
  language.value=next
  document.documentElement.lang=next
  document.title=copy[next].title
  const canonical=document.querySelector<HTMLLinkElement>('link[rel="canonical"]')
  const link=document.querySelector<HTMLLinkElement>('link[hreflang="'+next+'"]')
  if(!canonical || !link) return
  canonical.href=link.href
  const image=new URL('../'+screenshotDirectory(next)+'social-radar-'+next+'.png',link.href).href
  const update=(selector:string,value:string)=>{
    document.querySelectorAll<HTMLMetaElement>(selector).forEach(tag=>{ tag.content=value })
  }
  update('[property="og:url"]',link.href)
  update('[property="og:title"],[name="twitter:title"]',t.value.title)
  update('[name="description"],[property="og:description"],[name="twitter:description"]',t.value.description)
  update('[property="og:image"],[name="twitter:image"]',image)
  update('[property="og:locale"]',locale[next].replace('-','_'))
  update('[property="og:locale:alternate"]',locale[next==='en'?'es':'en'].replace('-','_'))
  update('[property="og:image:alt"]',t.value.heroAlt)
}
function changeLanguage(next: Language) {
  if(next===language.value) return
  save('radar-language',next)
  history.pushState(null,'',base+next+'/'+location.search+location.hash)
  applyLanguage(next)
}
function restoreLanguage() {
  const route=location.pathname.slice(base.length).split('/')[0]
  const next=route==='en'?'en':'es'
  if(next!==language.value){
    save('radar-language',next)
    applyLanguage(next)
  }
}
onUnmounted(()=>window.removeEventListener('popstate',restoreLanguage))
const links = computed(() => [
  ['funciones', t.value.features], ['tecnologia', t.value.technology],
  ['descargas', t.value.downloads], ['versiones', t.value.versions], ['faq', 'FAQ'],
])
const featureIcons = [BatteryMedium, Gamepad2, Activity, History, Bell, SlidersHorizontal]
const theme = ref<Theme>('system')
const { detected, platform, selected, assets, asset, detect, choosePlatform, chooseFile }=useDownloads()
const menuOpen = ref(false)
const mobileMenu = ref<HTMLButtonElement>()
function setTheme(mode: Theme) {
  theme.value = mode
  document.documentElement.dataset.theme = mode
  save('radar-theme', mode)
}

function closeMenu(restoreFocus = false) {
  menuOpen.value = false
  if (restoreFocus) mobileMenu.value?.focus()
}

onMounted(() => {
  if(props.preferred && props.preferred!==language.value){
    history.replaceState(null,'',base+props.preferred+'/'+location.search+location.hash)
  }
  applyLanguage(props.preferred ?? language.value)
  window.addEventListener('popstate',restoreLanguage)
  const preferred = stored('radar-theme')
  if (preferred === 'dark' || preferred === 'light' || preferred === 'system') theme.value = preferred
  document.documentElement.dataset.theme = theme.value
  const browser = navigator as Navigator & { userAgentData?: { platform?: string } }
  detect(visitorPlatform(browser.userAgentData?.platform || browser.platform, browser.userAgent, browser.maxTouchPoints))
})
</script>

<template>
  <a class="skip-link" href="#contenido">{{ t.skip }}</a>
  <header class="site-header" @keydown.esc="menuOpen && closeMenu(true)">
    <div class="header-content wrap">
      <a class="brand" href="#inicio" @click="closeMenu()">
        <img :src="base + 'icons/logo.png'" alt="" width="34" height="34">
        <span>Radar de Batería</span>
      </a>
      <nav id="main-navigation" :aria-label="t.navigation" :class="{ 'nav-open': menuOpen }">
        <a v-for="[id, label] in links" :key="id" :href="'#' + id" @click="closeMenu()">{{ label }}</a>
      </nav>
      <div class="header-actions">
        <Preferences :language="language" @language="changeLanguage" :theme="theme" compact @theme="setTheme" />
        <a class="icon-button header-github" :href="repository" :aria-label="t.source"><Github :size="19" aria-hidden="true" /></a>
        <a class="button button-small header-download" href="#descargas">{{ t.download }} <ArrowDown :size="15" aria-hidden="true" /></a>
        <button ref="mobileMenu" class="icon-button mobile-menu" type="button" :aria-expanded="menuOpen"
          :aria-label="menuOpen ? t.close : t.menu" aria-controls="main-navigation" @click="menuOpen = !menuOpen">
          <X v-if="menuOpen" :size="22" aria-hidden="true" /><Menu v-else :size="22" aria-hidden="true" />
        </button>
      </div>
    </div>
  </header>

  <main id="contenido" tabindex="-1">
    <Hero :language="language" :theme="theme" :asset="asset" :platform="platform" />

    <div class="assurances" aria-label="Radar de Batería">
      <div class="wrap assurance-grid">
        <span><UserRound :size="19" aria-hidden="true" /> {{ t.privacyItems[1] }}</span>
        <span><Cpu :size="19" aria-hidden="true" /> Rust · Tauri 2</span>
        <span><ShieldCheck :size="19" aria-hidden="true" /> {{ t.privacyItems[0] }}</span>
        <span><Code2 :size="19" aria-hidden="true" /> {{ t.openSource }} · MIT</span>
      </div>
    </div>

    <Showcase :language="language" :theme="theme" />

    <section id="funciones" class="section feature-section" aria-labelledby="feature-title">
      <div class="wrap">
        <div class="section-heading"><span class="eyebrow">{{ t.features }}</span><h2 id="feature-title">{{ t.featureTitle }}</h2></div>
        <div class="features-grid">
          <article v-for="([title, description], index) in t.featureList" :key="title" class="feature">
            <span class="feature-icon"><component :is="featureIcons[index]" :size="23" aria-hidden="true" /></span>
            <h3>{{ title }}</h3>
            <p>{{ description }}</p>
          </article>
        </div>
      </div>
    </section>

    <section id="tecnologia" class="section wrap technology" aria-labelledby="tech-title">
      <div class="section-heading">
        <span class="eyebrow">{{ t.technology }}</span>
        <h2 id="tech-title">{{ t.technologyTitle }}</h2>
        <p>{{ t.technologyText }}</p>
        <ul class="tech-support"><li>{{ t.techWindows }}</li><li>{{ t.techLinux }}</li></ul>
        <a class="text-link" :href="repository + '/blob/main/docs/ARQUITECTURA.md'">{{ t.techSource }} <ArrowUpRight :size="16" aria-hidden="true" /></a>
      </div>
      <div class="tech-diagram">
        <div class="tech-node"><Laptop :size="20" aria-hidden="true" />{{ t.techInput }}</div>
        <div class="tech-node tech-engine"><Cpu :size="23" aria-hidden="true" />{{ t.techEngine }}</div>
        <div class="tech-branches">
          <div class="tech-node"><Database :size="18" aria-hidden="true" />{{ t.techStore }}</div>
          <div class="tech-node"><Activity :size="18" aria-hidden="true" />{{ t.techAnalysis }}</div>
        </div>
        <div class="tech-branches tech-output">
          <div class="tech-node"><Monitor :size="18" aria-hidden="true" />{{ t.techPanel }}</div>
          <div class="tech-node"><Gamepad2 :size="18" aria-hidden="true" />{{ t.techHud }}</div>
        </div>
      </div>
      <div class="tech-benefits">
        <article v-for="[title, description] in t.techBenefits" :key="title">
          <h3>{{ title }}</h3><p>{{ description }}</p>
        </article>
      </div>
    </section>

    <section class="section everyday-section" aria-labelledby="everyday-title">
      <div class="wrap">
        <div class="section-heading"><h2 id="everyday-title">{{ t.everydayTitle }}</h2></div>
        <div class="everyday-grid">
          <article v-for="([title, description], index) in t.everyday" :key="title">
            <component :is="[Gamepad2, Activity, Laptop][index]" :size="26" aria-hidden="true" />
            <h3>{{ title }}</h3><p>{{ description }}</p>
          </article>
        </div>
      </div>
    </section>

    <section id="privacidad" class="section privacy-section" aria-labelledby="privacy-title">
      <div class="privacy-layout wrap">
        <div class="section-heading">
          <span class="eyebrow">{{ t.privacyPolicy }}</span>
          <h2 id="privacy-title">{{ t.privacyTitle }}</h2>
          <p>{{ t.privacyText }}</p>
          <ul class="privacy-items"><li v-for="item in t.privacyItems" :key="item"><ShieldCheck :size="16" aria-hidden="true" />{{ item }}</li></ul>
        </div>
        <div class="privacy-details">
          <HardDrive :size="27" aria-hidden="true" />
          <p>{{ t.privacyApp }}</p>
          <p>{{ t.privacyWeb }}</p>
          <a class="text-link" href="https://www.cloudflare.com/privacypolicy/">{{ t.cloudflarePrivacy }} <ArrowUpRight :size="16" aria-hidden="true" /></a>
          <a class="text-link" href="https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement">{{ t.githubPrivacy }} <ArrowUpRight :size="16" aria-hidden="true" /></a>
        </div>
      </div>
    </section>

    <Downloads :language="language" :detected="detected" :platform="platform" :selected="selected" :assets="assets" :asset="asset" @platform="choosePlatform" @file="chooseFile" />
    <PlatformComparison :language="language" />

    <ReleaseHistory :language="language" />
    <FrequentlyAsked :language="language" />

    <section class="community wrap" aria-labelledby="community-title">
      <div>
        <span class="eyebrow">{{ t.openSource }}</span>
        <h2 id="community-title">{{ t.communityTitle }}</h2><p>{{ t.communityText }}</p>
      </div>
      <div class="community-links">
        <a class="button button-primary" :href="repository"><Github :size="19" aria-hidden="true" />{{ t.source }}</a>
        <a class="text-link" :href="repository + '/issues'">{{ t.issue }} <ArrowUpRight :size="15" aria-hidden="true" /></a>
        <a class="text-link" :href="docs">{{ t.documentation }} <ArrowUpRight :size="15" aria-hidden="true" /></a>
        <a class="text-link" :href="repository + '/pulls'">{{ t.contribute }} <ArrowUpRight :size="15" aria-hidden="true" /></a>
      </div>
    </section>
  </main>

  <footer class="site-footer">
    <div class="wrap footer-grid">
      <div>
        <a class="brand" href="#inicio"><img :src="base + 'icons/logo.png'" alt="" width="34" height="34">Radar de Batería</a>
        <p>{{ t.footerText }}</p>
      </div>
      <div class="footer-links">
        <a href="#descargas">{{ t.downloads }}</a><a href="#versiones">{{ t.versions }}</a><a href="#faq">FAQ</a>
        <a :href="docs">{{ t.documentation }}</a><a :href="repository + '/issues'">{{ t.issue }}</a><a href="#privacidad">{{ t.privacyPolicy }}</a>
        <a :href="repository + '/blob/main/LICENSE'">{{ t.license }}</a><a :href="repository + '/blob/main/docs/LICENCIAS-TERCEROS.md'">{{ t.credits }}</a>
        <a :href="repository">GitHub <ArrowUpRight :size="13" aria-hidden="true" /></a>
      </div>
      <Preferences :language="language" @language="changeLanguage" :theme="theme" @theme="setTheme" />
      <p class="attribution">{{ t.attribution }} <a href="https://github.com/battery-hub/battery-hub">Battery Hub <ArrowRight :size="13" aria-hidden="true" /></a></p>
    </div>
  </footer>
</template>
