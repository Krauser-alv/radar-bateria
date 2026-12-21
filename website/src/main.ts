import { createApp, createSSRApp } from 'vue'
import App from './App.vue'
import { base, type Language } from './content'
import { stored } from './model'
import './style.css'

const decodedPath = location.pathname.slice(base.length)
const routeLanguage = decodedPath.split('/')[0]
const mountedRoot = document.getElementById('app')!
const hasStaticContent = Boolean(mountedRoot.firstElementChild)
const manual = stored('radar-language')
const preferred = manual === 'es' || manual === 'en' ? manual : navigator.language.toLowerCase().startsWith('en') ? 'en' : 'es'

const language: Language = routeLanguage === 'en' ? 'en' : 'es'
const create = hasStaticContent ? createSSRApp : createApp
create(App, { language, preferred: routeLanguage ? language : preferred }).mount(mountedRoot)
