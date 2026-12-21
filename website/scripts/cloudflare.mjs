import { createHash } from 'node:crypto'
import { setTimeout as sleep } from 'node:timers/promises'
import { pathToFileURL } from 'node:url'

const site = 'https://batteryradar.pages.dev'
const hookPattern = /^https:\/\/api\.cloudflare\.com\/client\/v4\/pages\/webhooks\/deploy_hooks\/[a-f0-9-]+$/i

async function deployed(commit, catalogHash) {
  const get = async file => {
    const response = await fetch(site + '/data/' + file + '?check=' + Date.now(), {
      redirect: 'error', signal: AbortSignal.timeout(10000),
    })
    if (!response.ok) throw Error('HTTP ' + response.status)
    return response.text()
  }
  try {
    if ((await get('commit.txt')).trim() !== commit) return false
    const catalog = await get('releases.json')
    return createHash('sha256').update(catalog).digest('hex') === catalogHash
  } catch {
    return false
  }
}

async function trigger(hook) {
  if (!hookPattern.test(hook)) throw Error('Falta el enlace válido de Cloudflare Pages.')
  try {
    const response = await fetch(hook, {
      method: 'POST', body: '', redirect: 'error', signal: AbortSignal.timeout(20000),
    })
    if (response.ok && (await response.json()).success === true) return
  } catch {
    // Fetch errors can include the private URL.
  }
  throw Error('Cloudflare no confirmó la solicitud de despliegue.')
}

export async function ensureDeployment({ current, deploy, pause = sleep, push }) {
  if (await current()) return 'El sitio ya está actualizado.'
  if (push) {
    // Give the native Git integration time to finish before using the hook.
    for (let i = 0; i < 6; i++) {
      await pause(10000)
      if (await current()) return 'Despliegue nativo verificado.'
    }
  }
  await deploy()
  console.log('Cloudflare aceptó la solicitud. Verificando el sitio público.')
  for (let i = 0; i < 30; i++) {
    await pause(10000)
    if (await current()) return 'Despliegue de respaldo verificado.'
  }
  throw Error('El sitio público no coincide con el commit y el catálogo validados.')
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const { SITE_COMMIT, CATALOG_HASH, DEPLOY_HOOK, GITHUB_EVENT_NAME } = process.env
  if (!/^[a-f0-9]{40}$/.test(SITE_COMMIT) || !/^[a-f0-9]{64}$/.test(CATALOG_HASH)) {
    throw Error('Faltan los datos de la compilación validada.')
  }
  console.log(await ensureDeployment({
    current: () => deployed(SITE_COMMIT, CATALOG_HASH),
    deploy: () => trigger(DEPLOY_HOOK),
    push: GITHUB_EVENT_NAME === 'push',
  }))
}
