import data from './releases.json'
import { locale, type Language } from './content'
import type { Platform } from './platform'
export { visitorPlatform } from './platform'
export type { Platform, VisitorPlatform } from './platform'

export type Theme = 'system' | 'light' | 'dark'
export type Format = 'setup' | 'portable-exe' | 'portable-zip' | 'deb' | 'rpm' | 'appimage'

export interface Asset {
  platform: Exclude<Platform, 'macos'>
  arch: string
  format: Format
  file: string
  url: string
  bytes: number
  sha256: string | null
}

interface Release {
  version: string
  title: string
  url: string
  date: string
  preview: boolean
  notes: { kind: string; text: string }[]
  assets: Asset[]
}

export const versions = data.versions as Release[]
export const stable = versions.find(release => release.version === data.stable)!
export const platformNames = { windows: 'Windows', linux: 'Linux', macos: 'macOS' }

const preference: Format[] = ['setup', 'portable-exe', 'portable-zip', 'appimage', 'deb', 'rpm']

export function packages(platform: Platform) {
  return stable.assets.filter(asset => asset.platform === platform)
    .sort((a, b) => preference.indexOf(a.format) - preference.indexOf(b.format))
}

export function formatDate(date: string, language: Language) {
  return new Intl.DateTimeFormat(locale[language], { dateStyle: 'long', timeZone: 'UTC' }).format(new Date(date))
}

export function formatSize(bytes: number, language: Language) {
  return new Intl.NumberFormat(locale[language], { maximumFractionDigits: 1 }).format(bytes / 1_000_000) + ' MB'
}

export function stored(key: string) {
  try { return localStorage.getItem(key) } catch { return null }
}

export function save(key: string, value: string) {
  try { localStorage.setItem(key, value) } catch { /* The controls still work for this session. */ }
}
