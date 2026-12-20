import { computed, ref } from 'vue'
import { stable, type VisitorPlatform } from './model'
import { packagesFor, platformDownload, selectedDownload, type DownloadPlatform } from './download-selection'

const key='radar-download-selection'

export function useDownloads() {
  const detected=ref<VisitorPlatform|null>(null)
  const platform=ref<DownloadPlatform>('windows')
  const selected=ref('')
  const manuallySelected=ref(false)
  const assets=computed(()=>packagesFor(stable.assets,platform.value))
  const asset=computed(()=>selectedDownload(stable.assets,platform.value,selected.value))

  function persist() {
    try {
      sessionStorage.setItem(key,JSON.stringify({platform:platform.value,file:selected.value}))
    } catch { /* The selection remains available in memory. */ }
  }

  function detect(value:VisitorPlatform) {
    detected.value=value
    if(manuallySelected.value) return
    try {
      const saved=JSON.parse(sessionStorage.getItem(key) ?? 'null')
      if(saved && (saved.platform==='' || ['windows','linux','macos'].includes(saved.platform))) {
        platform.value=saved.platform
        selected.value=assets.value.some(a=>a.file===saved.file)?saved.file:''
        manuallySelected.value=true
        return
      }
    } catch { /* Ignore an unavailable or invalid preference. */ }
    platform.value=platformDownload(value)
    selected.value=''
  }

  function choosePlatform(value:DownloadPlatform) {
    platform.value=value
    selected.value=''
    manuallySelected.value=true
    persist()
  }

  function chooseFile(file:string) {
    selected.value=assets.value.some(a=>a.file===file)?file:''
    manuallySelected.value=true
    persist()
  }

  return {detected,platform,selected,assets,asset,detect,choosePlatform,chooseFile}
}
