import { test } from 'node:test'
import assert from 'node:assert/strict'
import { certificat, composes, domaines, failles, images, nomImage, pagesOuvertes, refus } from './analyser.mjs'

test('toutes les images du compose sont analysées', () => {
  const compose = composes()
  const l = images(compose)
  assert.equal(l.length, new Set(compose.match(/^ +image: .+$/gm)).size)
  assert.ok(l.includes('ghcr.io/plblsfr/tirelire:latest') && !l.some((i) => i.includes('$')))
  assert.equal(nomImage('ghcr.io/plblsfr/tirelire:latest'), 'Image tirelire:latest')
  assert.equal(nomImage('redis:8-alpine@sha256:ab'), 'Image redis:8-alpine')
})

test('un résultat de Trivy devient une liste de failles', () => {
  assert.deepEqual(failles([{ Target: 'x' }, { Vulnerabilities: [{ VulnerabilityID: 'CVE-1', PkgName: 'p', InstalledVersion: '1', Severity: 'HIGH' }] }]),
    [{ id: 'CVE-1', package: 'p', version: '1', fixed: '', severity: 'HIGH', title: '' }])
})

test('seule une page interne qui répond est signalée', async () => {
  const reponses = { 'https://plbls.fr/.env': [200, 'text/html; charset=utf-8'], 'https://plbls.fr/.git/HEAD': [200, 'text/plain'], 'https://auth.plbls.fr/admin/': [200, 'text/html'], 'https://a.fr/': [404, 'text/html'], 'https://b.fr/': [302, ''] }
  const lire = async (u) => { if (!reponses[u]) throw new Error('refusé'); const [status, type] = reponses[u]; return { ok: status === 200, headers: new Headers({ 'content-type': type }) } }
  const vues = await pagesOuvertes([...Object.keys(reponses), 'https://injoignable.fr/'], lire)
  assert.deepEqual(vues.map((v) => v.package), ['https://plbls.fr/.git/HEAD', 'https://auth.plbls.fr/admin/'])
})

test('un refus dit s’il vient de Sentinelle ou de ce qui est devant', async () => {
  assert.equal(await refus(Response.json({ message: 'jeton de service attendu' }, { status: 401 })), 'Sentinelle répond 401 : jeton de service attendu')
  assert.equal(await refus(new Response('<html>', { status: 403, headers: { 'content-type': 'text/html', server: 'cloudflare', 'cf-ray': 'a1' } })), '403 avant d’atteindre Sentinelle, par cloudflare (cf-ray a1)')
})

test('les certificats surveillés sont ceux des adresses publiques, sans Tanière', () => {
  assert.deepEqual(domaines({ DOMAINE: 'a.fr', WEB: 'https://a.fr', API: 'https://api.a.fr/x', APPS: 'https://a.fr,tauri://localhost', VOIX: 'wss://voix.a.fr', TIERS: 'https://api.b.fr', INTERNE: 'http://aegis:8080', TANIERE_URL: 'https://taniere.a.fr' }), ['a.fr', 'api.a.fr', 'voix.a.fr'])
})

test('un certificat est signalé 14 jours avant, puis en urgence', () => {
  const dans = (j) => certificat('a.fr', j * 86_400_000, 0).map((f) => f.severity)
  assert.deepEqual([dans(30), dans(10), dans(3), dans(-1)], [[], ['HIGH'], ['CRITICAL'], ['CRITICAL']])
})
