import { test } from 'node:test'
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { runInNewContext } from 'node:vm'

const lire = (chemin) => readFileSync(new URL(`../${chemin}`, import.meta.url), 'utf8')

test('config.js écrit au démarrage de web est lisible par le navigateur', () => {
  const dossier = mkdtempSync(join(tmpdir(), 'config-web-'))
  try {
    for (const d of ['usr/share/nginx/html/solo/pellicule', 'etc/nginx']) mkdirSync(join(dossier, d), { recursive: true })
    writeFileSync(join(dossier, 'etc/plbls.env'), lire('plbls.env'))
    const script = lire('web/estompe/plateforme/docker/40-estompe-config.sh').replace(/(?<=^|[\s"])\/(?=(usr|etc)\/)/gm, `${dossier}/`)
    execFileSync('sh', ['-c', script], { env: { PATH: process.env.PATH } })
    const [page, solo] = ['', 'solo/pellicule/'].map((d) => {
      const contexte = {}
      runInNewContext(readFileSync(join(dossier, `usr/share/nginx/html/${d}config.js`), 'utf8'), contexte)
      return contexte
    })
    const valeurs = Object.fromEntries([...lire('plbls.env').matchAll(/^([A-Z_]+)=(.*)$/gm)].map((m) => [m[1], m[2]]))
    assert.equal(page.__ESTOMPE__.apiUrl, valeurs.API_URL)
    assert.equal(page.__ESTOMPE__.gatewayUrl, valeurs.GATEWAY_URL)
    assert.deepEqual(Object.entries(page.__ESTOMPE__).filter(([, v]) => !v), [])
    assert.deepEqual({ ...solo.__ESTOMPE__ }, { gatewayUrl: valeurs.GATEWAY_URL, pelliculeUrl: valeurs.PELLICULE_PUBLIC_URL, webUrl: valeurs.WEB_PUBLIC_URL })
  } finally {
    rmSync(dossier, { recursive: true })
  }
})
