import { createApp, createSSRApp } from 'vue'
import App from './App.vue'
import { base, copy, type Language } from './content'
import { stored } from './model'
import './style.css'

const decodedPath = location.pathname.slice(base.length)
const routeLanguage = decodedPath.split('/')[0]
const mountedRoot = document.getElementById('app')!
const hasStaticContent = Boolean(mountedRoot.firstElementChild)
const manual = stored('radar-language')
const preferred = manual === 'es' || manual === 'en' ? manual : navigator.language.toLowerCase().startsWith('en') ? 'en' : 'es'

if (!routeLanguage && preferred === 'en') {
  location.replace(`${base}en/${location.search}${location.hash}`)
} else {
  const language: Language = routeLanguage === 'en' ? 'en' : 'es'
  document.documentElement.lang = language
  document.title = copy[language].title
  const create = hasStaticContent ? createSSRApp : createApp
  create(App, { language }).mount(mountedRoot)
}
