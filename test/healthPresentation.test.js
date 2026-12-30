import test from 'node:test'
import assert from 'node:assert/strict'
import {buildChart, buildDischargeChart} from '../src/healthPresentation.js'

test('buildChart returns empty for null/empty', () => {
  assert.equal(buildChart(null), '')
  assert.equal(buildChart(undefined), '')
  assert.equal(buildChart([]), '')
})

test('buildChart returns empty for NaN/Infinity', () => {
  assert.equal(buildChart([NaN]), '')
  assert.equal(buildChart([Infinity]), '')
  assert.equal(buildChart([-Infinity]), '')
})

test('buildChart returns empty when max <= 0', () => {
  assert.equal(buildChart([0, 0, 0]), '')
  assert.equal(buildChart([-5, -3]), '')
})

test('buildChart returns string for valid data', () => {
  const result = buildChart([30, 50, 20])
  assert.ok(typeof result === 'string' && result.length > 0)
})

test('buildDischargeChart returns null for null/empty', () => {
  assert.equal(buildDischargeChart(null), null)
  assert.equal(buildDischargeChart(undefined), null)
  assert.equal(buildDischargeChart([]), null)
})

test('buildDischargeChart returns null for invalid points', () => {
  assert.equal(buildDischargeChart([[NaN, 80]]), null)
  assert.equal(buildDischargeChart([[0, NaN]]), null)
})

test('buildDischargeChart returns object with path for valid data', () => {
  const result = buildDischargeChart([[0, 80], [100, 40]], false)
  assert.ok(result !== null)
  assert.ok(typeof result.path === 'string')
  assert.ok(result.first !== undefined)
  assert.ok(result.last !== undefined)
})

test('buildChart keeps valid zeros and rejects negative values', () => {
  assert.equal(buildChart([0, 10, 0]), '3,31 100,4 197,31')
  assert.equal(buildChart([10, -1, 20]), '')
})

test('buildDischargeChart keeps valid zeros and rejects invalid levels', () => {
  const result = buildDischargeChart([[0, 0], [10, 50]], false)
  assert.ok(result !== null)
  assert.equal(result.first, 0)
  assert.equal(result.last, 50)
  assert.ok(!result.path.includes('NaN'))
  assert.equal(buildDischargeChart([[0, 80], [10, 120]], false), null)
  assert.equal(buildDischargeChart([[0, 3], [60, 4]], true), null)
  assert.ok(buildDischargeChart([[0, 3], [60, 0], [120, 1]], true).path.includes(' H'))
})

test('buildDischargeChart rejects unordered or repeated intermediate times', () => {
  assert.equal(buildDischargeChart([[0, 80], [200, 40], [100, 30], [300, 20]], false), null)
  assert.equal(buildDischargeChart([[0, 80], [100, 60], [100, 50], [200, 20]], false), null)
  assert.equal(buildDischargeChart([[0, 80], [100, 60], [50, 50], [200, 20]], false), null)
})
