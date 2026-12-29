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
    for (const d of ['usr/share/nginx/html', 'etc/nginx']) mkdirSync(join(dossier, d), { recursive: true })
    writeFileSync(join(dossier, 'etc/plbls.env'), lire('plbls.env'))
    const script = lire('web/estompe/plateforme/docker/40-estompe-config.sh').replace(/(?<=^|[\s"])\/(?=(usr|etc)\/)/gm, `${dossier}/`)
    execFileSync('sh', ['-c', script], { env: { PATH: process.env.PATH } })
    const page = {}
    runInNewContext(readFileSync(join(dossier, 'usr/share/nginx/html/config.js'), 'utf8'), page)
    const valeurs = Object.fromEntries([...lire('plbls.env').matchAll(/^([A-Z_]+)=(.*)$/gm)].map((m) => [m[1], m[2]]))
    assert.equal(page.__ESTOMPE__.apiUrl, valeurs.API_URL)
    assert.equal(page.__ESTOMPE__.gatewayUrl, valeurs.GATEWAY_URL)
    assert.deepEqual(Object.entries(page.__ESTOMPE__).filter(([, v]) => !v), [])
  } finally {
    rmSync(dossier, { recursive: true })
  }
})
