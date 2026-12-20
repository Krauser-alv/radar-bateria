import test from 'node:test'
import assert from 'node:assert/strict'
import { visitorPlatform } from '../src/platform.ts'

const examples = [
  ['Win32', 'Windows NT 10.0; Win64; x64', 0, 'windows'],
  ['Linux x86_64', 'X11; Linux x86_64', 0, 'linux'],
  ['MacIntel', 'Macintosh; Intel Mac OS X 10_15_7', 0, 'macos'],
  ['MacIntel', 'Macintosh; Intel Mac OS X 10_15_7', 5, 'ios'],
  ['Linux armv8l', 'Linux; Android 16', 5, 'android'],
  ['iPhone', 'iPhone; CPU iPhone OS', 5, 'ios'],
  ['Linux x86_64', 'X11; CrOS x86_64', 0, 'unknown'],
  ['', '', 0, 'unknown'],
]
for (const [platform, ua, points, expected] of examples) {
  test('local operating system detection: ' + platform + ' / ' + expected, () => {
    assert.equal(visitorPlatform(platform, ua, points), expected)
  })
}
