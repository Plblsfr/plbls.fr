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
    for (const d of ['usr/share/nginx/html/.well-known', 'etc/nginx']) mkdirSync(join(dossier, d), { recursive: true })
    writeFileSync(join(dossier, 'etc/plbls.env'), lire('plbls.env'))
    const script = lire('web/plbls/plateforme/docker/40-estompe-config.sh').replace(/(?<=^|[\s"])\/(?=(usr|etc)\/)/gm, `${dossier}/`)
    const lancer = (env = {}) => execFileSync('sh', ['-c', script], { env: { PATH: process.env.PATH, ...env }, stdio: 'pipe' })
    for (const chemin of ['pellicule', '/', '/pellicule/', '/a b', 'https://exemple.fr/pellicule']) assert.throws(() => lancer({ PELLICULE_APP_CHEMIN: chemin }), /PELLICULE_APP_CHEMIN invalide|valeur de configuration/)
    lancer({ PELLICULE_APP_CHEMIN: '/photos' })
    assert.match(readFileSync(join(dossier, 'etc/nginx/pellicule-app.inc'), 'utf8'), /location \^~ \/photos\/ \{\n {4}rewrite \^\/photos\(\/\(config/)
    lancer()
    const page = {}
    runInNewContext(readFileSync(join(dossier, 'usr/share/nginx/html/config.js'), 'utf8'), page)
    const valeurs = Object.fromEntries([...lire('plbls.env').matchAll(/^([A-Z_]+)=(.*)$/gm)].map((m) => [m[1], m[2]]))
    assert.equal(page.__ESTOMPE__.apiUrl, valeurs.API_URL)
    assert.equal(page.__ESTOMPE__.gatewayUrl, valeurs.GATEWAY_URL)
    assert.deepEqual(
      JSON.parse(readFileSync(join(dossier, 'usr/share/nginx/html/.well-known/assetlinks.json'), 'utf8')).map(({ target: t }) => [t.package_name, ...t.sha256_cert_fingerprints]),
      [['fr.plbls.estompe', valeurs.GATEWAY__PASSKEYS__ANDROID_CERT], ['fr.plbls.taniere', valeurs.GATEWAY__PASSKEYS__TANIERE_CERT]],
    )
    assert.equal(page.__ESTOMPE__.fuseau, valeurs.FUSEAU)
    assert.equal(page.__ESTOMPE__.capturesMax, Number(valeurs.TANIERE_CAPTURES_MAX))
    assert.deepEqual(Object.entries(page.__ESTOMPE__).filter(([, v]) => !v), [])
  } finally {
    rmSync(dossier, { recursive: true })
  }
})
