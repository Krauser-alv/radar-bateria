import test from 'node:test'
import assert from 'node:assert/strict'
import { ensureDeployment } from './cloudflare.mjs'

function scenario(push, readyAt) {
  let checks = 0, requests = 0
  const run = () => ensureDeployment({
    push,
    current: async () => ++checks >= readyAt,
    deploy: async () => { requests++ },
    pause: async () => {},
  })
  return { run, counts: () => [checks, requests] }
}

for (const [title, push, readyAt, expected] of [
  ['Sitio ya actualizado', false, 1, 0],
  ['La integración nativa completa el push', true, 5, 0],
  ['Un push sin despliegue activa un solo respaldo', true, 10, 1],
  ['Un cambio de catálogo sin push activa el despliegue', false, 2, 1],
]) {
  test(title, async () => {
    const { run, counts } = scenario(push, readyAt)
    await run()
    assert.deepEqual(counts(), [readyAt, expected])
  })
}

test('Una solicitud aceptada sin publicación termina en error', async () => {
  const { run, counts } = scenario(false, Infinity)
  await assert.rejects(run, /sitio público/)
  assert.equal(counts()[1], 1)
})
