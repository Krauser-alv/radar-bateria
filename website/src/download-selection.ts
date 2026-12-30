import type { Asset, Format } from './model'
import type { Platform, VisitorPlatform } from './platform'

export type DownloadPlatform = Platform | ''
const order: Format[] = ['setup', 'portable-exe', 'portable-zip', 'deb', 'rpm', 'appimage']

export function platformDownload(platform: VisitorPlatform | null): DownloadPlatform {
  return platform === 'windows' || platform === 'linux' || platform === 'macos' ? platform : ''
}

export function packagesFor(assets: Asset[], platform: DownloadPlatform): Asset[] {
  return assets.filter(file => !platform || file.platform === platform)
    .sort((a, b) => order.indexOf(a.format) - order.indexOf(b.format))
}

export function recommendedDownload(assets: Asset[], platform: DownloadPlatform): Asset | null {
  if (platform !== 'windows') return null
  return packagesFor(assets, platform)[0] ?? null
}
