export type Platform = 'windows' | 'linux' | 'macos'
export type VisitorPlatform = Platform | 'android' | 'ios' | 'unknown'

export function visitorPlatform(platform: string, userAgent: string, touchPoints = 0): VisitorPlatform {
  const value = `${platform} ${userAgent}`
  if (/Android/i.test(value)) return 'android'
  if (/iPad|iPhone|iPod/i.test(value) || /MacIntel/.test(platform) && touchPoints > 1) return 'ios'
  if (/Windows|Win32|Win64/i.test(value)) return 'windows'
  if (/Mac/i.test(value)) return 'macos'
  if (/Linux|X11/i.test(value) && !/CrOS/i.test(value)) return 'linux'
  return 'unknown'
}
