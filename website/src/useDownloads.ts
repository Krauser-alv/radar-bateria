import { computed, ref } from 'vue'
import { stable, type VisitorPlatform } from './model'
import { packagesFor, platformDownload, recommendedDownload, type DownloadPlatform } from './download-selection'

const key = 'radar-download-selection'

export function useDownloads() {
  const detected = ref<VisitorPlatform | null>(null)
  const platform = ref<DownloadPlatform>('')
  const manuallySelected = ref(false)
  const assets = computed(() => packagesFor(stable.assets, platform.value))
  const asset = computed(() => recommendedDownload(stable.assets, platform.value))

  function detect(value: VisitorPlatform) {
    detected.value = value
    if (manuallySelected.value) return
    try {
      const saved = JSON.parse(sessionStorage.getItem(key) ?? 'null')
      if (saved && (saved.platform === '' || ['windows', 'linux', 'macos'].includes(saved.platform))) {
        platform.value = saved.platform
        manuallySelected.value = true
        return
      }
    } catch { /* Keep working in memory if storage is unavailable. */ }
    platform.value = platformDownload(value)
  }

  function choosePlatform(value: DownloadPlatform) {
    platform.value = value
    manuallySelected.value = true
    try {
      sessionStorage.setItem(key, JSON.stringify({ platform: value }))
    } catch { /* Keep the manual selection in memory. */ }
  }

  return { detected, platform, assets, asset, detect, choosePlatform }
}
