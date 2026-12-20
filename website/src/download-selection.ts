import type { Asset, Format } from './model'
import type { Platform, VisitorPlatform } from './platform'

export type DownloadPlatform = Platform | ''
const order: Format[] = ['setup','portable-exe','portable-zip','deb','rpm','appimage']

export function platformDownload(platform: VisitorPlatform | null): DownloadPlatform {
  return platform === 'windows' || platform === 'linux' || platform === 'macos' ? platform : ''
}

export function packagesFor(assets: Asset[], platform: DownloadPlatform): Asset[] {
  return assets.filter(file=>file.platform===platform)
    .sort((a,b)=>order.indexOf(a.format)-order.indexOf(b.format))
}

export function selectedDownload(assets: Asset[], platform: DownloadPlatform, file: string): Asset | null {
  const compatible=packagesFor(assets,platform)
  if(file) return compatible.find(asset=>asset.file===file) ?? null
  // The Linux distribution cannot be inferred reliably from the browser.
  return platform==='windows'? compatible[0] ?? null : null
}
