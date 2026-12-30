export function buildChart(values) {
  if (!Array.isArray(values) || values.length < 2) return ''
  let max = 0
  for (let index = 0; index < values.length; index++) {
    const value = values[index]
    if (typeof value !== 'number' || !Number.isFinite(value) || value < 0) return ''
    if (value > max) max = value
  }
  if (max <= 0) return ''
  let points = ''
  for (let index = 0; index < values.length; index++) {
    if (index) points += ' '
    points += (3 + 194 * index / (values.length - 1)) + ',' + (31 - 27 * values[index] / max)
  }
  return points
}

export function buildDischargeChart(points, tier = false) {
  if (!Array.isArray(points) || points.length < 2) return null
  const ordinate = tier ? 3 : 100
  let start, previous, first, last
  for (let index = 0; index < points.length; index++) {
    const point = points[index]
    if (!Array.isArray(point) || point.length < 2) return null
    const at = point[0], level = point[1]
    if (typeof at !== 'number' || typeof level !== 'number' || !Number.isFinite(at) || !Number.isFinite(level)) return null
    if (level < 0 || level > ordinate) return null
    if (index) {
      if (at <= previous) return null
    } else {
      start = at
      first = level
    }
    previous = at
    last = level
  }
  const span = previous - start
  if (!Number.isFinite(span) || span <= 0) return null
  let path = ''
  for (let index = 0; index < points.length; index++) {
    const [at, level] = points[index]
    const x = 3 + 194 * (at - start) / span
    const y = 36 - 32 * level / ordinate
    if (!Number.isFinite(x) || !Number.isFinite(y)) return null
    path += index ? (tier ? ' H' + x + ' V' + y : ' L' + x + ',' + y) : 'M' + x + ',' + y
  }
  return { path, first, last }
}
