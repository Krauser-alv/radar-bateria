<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import {
  Activity, ArrowDown, ArrowDownToLine, ArrowRight, ArrowUpRight, BatteryMedium, Bell,
  ChevronDown, CircleHelp, Code2, Cpu, Database, Gamepad2, Github, HardDrive, History,
  Laptop, Menu, Monitor, ShieldCheck, SlidersHorizontal, SunMoon, X,
} from 'lucide-vue-next'
import { base, copy, docs, repository, type Language } from './content'
import { faq } from './faq'
import { formatDate, packages, platformNames, save, stable, stored, versions, visitorPlatform, type Theme, type VisitorPlatform } from './model'
import Downloads from './Downloads.vue'
import RadarPicture from './RadarPicture.vue'
import Showcase from './Showcase.vue'

const props = defineProps<{ language: Language }>()
const t = computed(() => copy[props.language])
const links = computed(() => [
  ['funciones', t.value.features], ['tecnologia', t.value.technology],
  ['descargas', t.value.downloads], ['versiones', t.value.versions], ['faq', 'FAQ'],
])
const featureIcons = [BatteryMedium, Gamepad2, Activity, History, Bell, SlidersHorizontal]
const theme = ref<Theme>('system')
const detected = ref<VisitorPlatform | null>(null)
const menuOpen = ref(false)
const shownVersions = ref(5)
const radar = ref<HTMLElement>()
const radarActive = ref(false)
const mobileMenu = ref<HTMLButtonElement>()
let observer: IntersectionObserver | undefined

const recommendation = computed(() => {
  const system = detected.value ?? 'windows'
  if (system !== 'windows' && system !== 'linux') return null
  const asset = packages(system)[0]
  return asset ? { asset, system } : null
})

function setTheme(event: Event) {
  theme.value = (event.target as HTMLSelectElement).value as Theme
  document.documentElement.dataset.theme = theme.value
  save('radar-theme', theme.value)
}

function setLanguage(event: MouseEvent, language: Language) {
  if (event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return
  save('radar-language', language)
  if (location.hash) {
    event.preventDefault()
    location.assign(`${base}${language}/${location.hash}`)
  }
}

function selectLanguage(event: Event) {
  const language = (event.target as HTMLSelectElement).value as Language
  save('radar-language', language)
  location.assign(`${base}${language}/${location.hash}`)
}

function closeMenu(restoreFocus = false) {
  menuOpen.value = false
  if (restoreFocus) mobileMenu.value?.focus()
}

onMounted(() => {
  const preferred = stored('radar-theme')
  if (preferred === 'dark' || preferred === 'light' || preferred === 'system') theme.value = preferred
  document.documentElement.dataset.theme = theme.value
  const browser = navigator as Navigator & { userAgentData?: { platform?: string } }
  detected.value = visitorPlatform(browser.userAgentData?.platform || browser.platform, browser.userAgent, browser.maxTouchPoints)
  if (radar.value && 'IntersectionObserver' in window) {
    observer = new IntersectionObserver(([entry]) => { radarActive.value = entry.isIntersecting }, { threshold: 0.05 })
    observer.observe(radar.value)
  }
})

onUnmounted(() => observer?.disconnect())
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
        <div class="language-switch" role="group" :aria-label="t.language">
          <a v-for="lang in (['es', 'en'] as const)" :key="lang" :href="base + lang + '/'"
            :lang="lang" :hreflang="lang" :aria-current="language === lang ? 'page' : undefined"
            :aria-label="lang === 'es' ? 'ES · Español' : 'EN · English'" @click="setLanguage($event, lang)">
            {{ lang.toUpperCase() }}
          </a>
        </div>
        <label class="icon-button theme-select">
          <SunMoon :size="18" aria-hidden="true" />
          <select :value="theme" :aria-label="t.theme" @change="setTheme">
            <option value="system">{{ t.system }}</option>
            <option value="light">{{ t.light }}</option>
            <option value="dark">{{ t.dark }}</option>
          </select>
        </label>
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
    <section id="inicio" class="hero" aria-labelledby="hero-title">
      <div class="hero-grid wrap">
        <div class="hero-content">
          <a class="release-badge" href="#versiones"><i aria-hidden="true"></i> {{ t.stable }} <strong>{{ stable.version }}</strong><ArrowUpRight :size="14" aria-hidden="true" /></a>
          <h1 id="hero-title">{{ t.heroFirst }}<span>{{ t.heroSecond }}</span></h1>
          <p class="hero-description">{{ t.description }}</p>
          <div class="hero-actions">
            <a class="button button-primary" :href="recommendation?.asset.url ?? '#descargas'">
              <ArrowDownToLine :size="19" aria-hidden="true" />
              {{ recommendation ? t.downloadFor + ' ' + platformNames[recommendation.system] : t.download }}
            </a>
            <a class="button button-quiet" :href="repository"><Github :size="18" aria-hidden="true" />{{ t.source }}</a>
          </div>
          <p class="hero-meta">{{ t.heroMeta }}</p>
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
            <img :src="base + 'images/windows-overlay.webp'" :alt="t.hudAlt" width="274" height="160" decoding="async">
            <span><span class="live-dot" aria-hidden="true"></span>{{ t.hudCaption }}</span>
          </a>
        </div>
      </div>
    </section>

    <div class="assurances" aria-label="Radar de Batería">
      <div class="wrap assurance-grid">
        <span><Monitor :size="19" aria-hidden="true" /> Windows · Linux</span>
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
          <a class="text-link" href="https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement">{{ t.githubPrivacy }} <ArrowUpRight :size="16" aria-hidden="true" /></a>
        </div>
      </div>
    </section>

    <Downloads :language="language" :detected="detected" />

    <section id="versiones" class="section version-section" aria-labelledby="versions-title">
      <div class="wrap narrow">
        <div class="section-heading"><h2 id="versions-title">{{ t.versionTitle }}</h2><p>{{ t.versionText }}</p></div>
        <details v-for="release in versions.slice(0, shownVersions)" :key="release.version" class="accordion release-item">
          <summary>
            <strong>{{ release.version }}</strong>
            <span>{{ release.title }}</span>
            <span v-if="release.version === stable.version" class="status-label">{{ t.current }}</span>
            <time :datetime="release.date">{{ formatDate(release.date, language) }}</time>
            <ChevronDown :size="18" aria-hidden="true" />
          </summary>
          <div class="accordion-body">
            <p v-if="language === 'en'" class="fine-print">{{ t.original }}</p>
            <div lang="es" class="release-notes">
              <template v-for="(note, index) in release.notes" :key="index">
                <h3 v-if="note.kind === 'heading'">{{ note.text }}</h3>
                <p v-else :class="{ 'release-bullet': note.kind === 'bullet' }">{{ note.text }}</p>
              </template>
            </div>
            <a class="text-link" :href="release.url">{{ t.official }} <ArrowUpRight :size="15" aria-hidden="true" /></a>
          </div>
        </details>
        <button v-if="versions.length > shownVersions" class="button button-quiet more-releases" type="button"
          @click="shownVersions += 5">{{ t.more }}</button>
      </div>
    </section>

    <section id="faq" class="section wrap narrow" aria-labelledby="faq-title">
      <div class="section-heading"><CircleHelp :size="25" class="heading-icon" aria-hidden="true" /><h2 id="faq-title">{{ t.faqTitle }}</h2><p>{{ t.faqText }}</p></div>
      <details v-for="[question, answer] in faq[language]" :key="question" class="accordion">
        <summary>{{ question }} <ChevronDown :size="18" aria-hidden="true" /></summary>
        <div class="accordion-body"><p>{{ answer }}</p></div>
      </details>
    </section>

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
      <div class="footer-preferences">
        <label>{{ t.language }}
          <select :value="language" @change="selectLanguage">
            <option value="es">Español</option><option value="en">English</option>
          </select>
        </label>
        <label>{{ t.theme }}
          <select :value="theme" @change="setTheme">
            <option value="system">{{ t.system }}</option><option value="light">{{ t.light }}</option><option value="dark">{{ t.dark }}</option>
          </select>
        </label>
      </div>
      <p class="attribution">{{ t.attribution }} <a href="https://github.com/battery-hub/battery-hub">Battery Hub <ArrowRight :size="13" aria-hidden="true" /></a></p>
    </div>
  </footer>
</template>
