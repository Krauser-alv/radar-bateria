import test from 'node:test'
import assert from 'node:assert/strict'
import {formatDuration} from '../src/formatDuration.js'

test('formatDuration null returns em dash', () => {
  assert.equal(formatDuration(null), '—')
})

test('formatDuration <1 min returns em dash', () => {
  assert.equal(formatDuration(0), '<1 min')
  assert.equal(formatDuration(-1), '<1 min')
  assert.equal(formatDuration(0.5), '<1 min')
})

test('formatDuration 59 returns 59 min', () => {
  assert.equal(formatDuration(59), '59 min')
})

test('formatDuration 60 returns 1 h', () => {
  assert.equal(formatDuration(60), '1 h')
})

test('formatDuration 61 returns 1 h 1 min', () => {
  assert.equal(formatDuration(61), '1 h 1 min')
})

test('formatDuration 1440 returns 1 d', () => {
  assert.equal(formatDuration(1440), '1 d')
})

test('formatDuration keeps compact days in devices and full hours in health and indicator', () => {
  assert.equal(formatDuration(1441), '1 d')
  assert.equal(formatDuration(1501), '1 d 1 h')
  assert.equal(formatDuration(1440, false), '24 h')
  assert.equal(formatDuration(1441, false), '24 h 1 min')
  assert.equal(formatDuration(1501, false), '25 h 1 min')
  assert.notEqual(formatDuration(1440, false), formatDuration(1441, false))
  assert.notEqual(formatDuration(1441, false), formatDuration(1501, false))
  assert.notEqual(formatDuration(1440), formatDuration(1501))
})
