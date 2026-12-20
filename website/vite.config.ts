import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'

export default defineConfig({
  base: process.env.RADAR_WEBSITE_BASE || '/radar-bateria/',
  plugins: [vue()],
  server: { host: 'localhost', port: 4173, strictPort: true },
  preview: { host: 'localhost', port: 4180, strictPort: true },
})
