export function formatDuration(minutes, compact = true) {
  if (minutes == null) return '—'
  if (!Number.isFinite(minutes)) return '—'
  if (minutes < 1) return '<1 min'
  if (compact && minutes >= 1440) {
    const d = Math.floor(minutes / 1440)
    const h = Math.floor(minutes / 60) % 24
    return d + ' d' + (h ? ' ' + h + ' h' : '')
  }
  if (minutes >= 60) {
    const h = Math.floor(minutes / 60)
    const r = minutes % 60
    return h + ' h' + (r ? ' ' + r + ' min' : '')
  }
  return minutes + ' min'
}

export function formatRuntimeRange(lowMinutes, highMinutes, compact = true, separator = ' – ') {
  const low = formatDuration(lowMinutes, compact)
  const high = formatDuration(highMinutes, compact)
  return '≈ ' + (low === high ? low : low + separator + high)
}
