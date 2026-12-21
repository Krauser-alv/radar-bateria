import { renderToString } from '@vue/server-renderer'
import { createSSRApp } from 'vue'
import App from './App.vue'
import { copy, site, screenshotDirectory, type Language } from './content'
import { stable } from './model'

export async function render(language: Language) {
  return {
    html: await renderToString(createSSRApp(App, { language })),
    title: copy[language].title,
    description: copy[language].description,
    version: stable.version,
    images: screenshotDirectory(language),
    site,
  }
}
