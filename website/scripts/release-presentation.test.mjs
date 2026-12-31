import test from 'node:test'
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
import { createServer } from 'vite'
import vue from '@vitejs/plugin-vue'

test('release history shows only the notes for the active language', async () => {
  const original = JSON.parse(await readFile(new URL('../src/releases.json', import.meta.url),'utf8'))
  const sample = original.versions.find(release => release.version === '1.2.3')
  const bilingual = {
    ...sample,
    notes: [{kind:'paragraph',text:'Nota en español.'}],
    notesEn: [{kind:'paragraph',text:'English note.'}],
  }
  const server = await createServer({
    root: fileURLToPath(new URL('../', import.meta.url)),
    configFile: false, logLevel: 'error',
    server: { middlewareMode: true, hmr: false, watch: null },
    plugins: [{
      name: 'isolated-release-catalog', enforce: 'pre',
      load(id) {
        if (id.replaceAll('\\', '/').endsWith('/src/releases.json')) {
          return JSON.stringify({ stable: '1.2.3', versions: [bilingual] })
        }
      },
    }, vue()],
  })
  try {
    const { render } = await server.ssrLoadModule('/src/entry-server.ts')
    const spanish = (await render('es')).html
    assert.match(spanish, /Nota en español\./)
    assert.doesNotMatch(spanish, /English note\./)
    assert.match(spanish, /<div lang="es" class="release-notes">/)
    const english = (await render('en')).html
    assert.match(english, /English note\./)
    assert.doesNotMatch(english, /Nota en español\./)
    assert.doesNotMatch(english, /Notas originales en español|Original release notes in Spanish/)
    assert.match(english, /<div lang="en" class="release-notes">/)
  } finally {
    await server.close()
  }
})

test('both rendered languages use the official stable download catalog before and after release', async () => {
  const original = JSON.parse(await readFile(new URL('../src/releases.json', import.meta.url),'utf8'))
  const sample = original.versions.find(release => release.version === '1.2.3')
  const fixture = (version, preview = false, local = false) => ({
    ...sample, version, preview,
    assets: sample.assets.map(asset => {
      const file = asset.file.replace(sample.version, version)
      return { ...asset, file, url: local ? '/radar-bateria/__review-downloads/' + file
        : asset.url.replaceAll(sample.version, version) }
    }),
  })
  const cases = [
    { stable: '1.2.3', versions: [fixture('1.2.3')] },
    { stable: '1.2.3', versions: [fixture('1.3.0', true), fixture('1.2.3')] },
    { stable: '1.3.0', versions: [fixture('1.3.0'), fixture('1.2.3')] },
    { stable: '1.3.1', versions: [fixture('1.3.1'), fixture('1.3.0'), fixture('1.2.3')] },
    { stable: '1.4.0', versions: [fixture('1.4.0'), fixture('1.3.0'), fixture('1.2.3')] },
    { stable: '1.3.0', localPreview: true, versions: [fixture('1.3.0', false, true), fixture('1.2.3')] },
  ]
  for (const snapshot of cases) {
    const server = await createServer({
      root: fileURLToPath(new URL('../', import.meta.url)),
      configFile: false, logLevel: 'error',
      server: { middlewareMode: true, hmr: false, watch: null },
      plugins: [{
        name: 'isolated-release-catalog', enforce: 'pre',
        load(id) {
          if (id.replaceAll('\\', '/').endsWith('/src/releases.json')) return JSON.stringify(snapshot)
        },
      }, vue()],
    })
    try {
      const { render } = await server.ssrLoadModule('/src/entry-server.ts')
      for (const language of ['es', 'en']) {
        const page = await render(language)
        assert.equal(page.version, snapshot.stable)
        const candidate = page.html.match(/<aside class="candidate"[\s\S]*?<\/aside>/)?.[0]
        assert.ok(candidate)
        assert.match(candidate, language === 'es' ? /Radar, adaptado a ti/ : /Radar, tailored to you/)
        assert.match(candidate, language === 'es' ? /Búsqueda global/ : /Global search/)
        assert.doesNotMatch(candidate, /En pruebas|In testing|todavía en pruebas|still in testing|candidate-status/i)
        const download = page.html.match(/<section id="descargas"[\s\S]*?<section id="versiones"/)?.[0]?.split('<section id="versiones"')[0]
        assert.ok(download)
        assert.equal((download.match(/class="package-card/g) ?? []).length, 6)
        const stable = snapshot.versions.find(release => release.version === snapshot.stable)
        for (const asset of stable.assets) assert.ok(download.includes(asset.url), asset.url)
        for (const release of snapshot.versions.filter(release => release.version !== snapshot.stable)) {
          for (const asset of release.assets) assert.ok(!download.includes(asset.url), 'Unexpected download from a different version')
        }
        assert.equal(download.includes('__review-downloads/'), Boolean(snapshot.localPreview))
        assert.equal(download.includes(language === 'es' ? 'archivos candidatos' : 'candidate files'), Boolean(snapshot.localPreview))
        assert.doesNotMatch(page.html, /images-1\.2\.0\//)
      }
    } finally {
      await server.close()
    }
  }
})
