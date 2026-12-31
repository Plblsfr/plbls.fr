import assert from 'node:assert/strict'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { cheminLibre, descriptionSources, empreinteSignee, nomPropre, verifierRequete, verifierSignature } from './coeur.mjs'

const CLE = 'dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEJBMjM2MDYzNkYzODRCMTUKUldRVlN6aHZZMkFqdXNBK1RSNytzZ3BhT1Vjek40bzBtdjdzWU9yV0I4WWtpSU54Zkg3ckRTTXUK'
const SIGNATURE = 'dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVRVlN6aHZZMkFqdWlTL3FOeElXZ0JkSi9rUFFRK0RFNWlwR2E3dlFDeUVoajBqOFMxZVJwZW9uRW1VVkpObjREZC9RU0N2S2lUanlmNFNaKzRjd3UzTzR1ZVl4SHJNYlFjPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4NjQ1NDE4CWZpbGU6ZgpQaDNWcDBtcU5kREpaOGZ4ZTRUWnFMZTBqNlRsSjhuWFZ4elJQSGZ2R0hJc3N2M0Q0L1BYS09CWnlVWjdra00zS1ZvaE1uOERudmtseVpmYlA2SGxCQT09Cg=='
const ADRESSES = { keycloak: 'https://auth.exemple.fr/realms/default', gateway: 'https://api.exemple.fr/security', web: 'https://exemple.fr' }

test('la signature de tauri signer est acceptée, un fichier ou une clé modifiés sont refusés', () => {
  const empreinte = (texte) => empreinteSignee().update(Buffer.from(texte)).digest()
  assert.equal(verifierSignature(empreinte('bonjour'), SIGNATURE, CLE), true)
  assert.equal(verifierSignature(empreinte('bonsoir'), SIGNATURE, CLE), false)
  assert.equal(verifierSignature(empreinte('bonjour'), '', CLE), false)
  const [entete, cle] = Buffer.from(CLE, 'base64').toString().split('\n')
  const autre = Buffer.from(cle, 'base64')
  autre[41] ^= 1
  const cleModifiee = Buffer.from([entete, autre.toString('base64'), ''].join('\n')).toString('base64')
  assert.equal(verifierSignature(empreinte('bonjour'), SIGNATURE, cleModifiee), false)
})

test('seuls Keycloak, le gateway et les mises à jour sont joignables', () => {
  const demande = (url, plus = {}) => () => verifierRequete({ methode: 'GET', url, enTetes: [], ...plus }, ADRESSES)
  assert.doesNotThrow(demande('https://auth.exemple.fr/realms/default/protocol/openid-connect/token', { methode: 'POST', enTetes: [['Content-Type', 'x']] }))
  assert.doesNotThrow(demande('https://api.exemple.fr/security/auth/me'))
  assert.doesNotThrow(demande('https://exemple.fr/updates/linux.json'))
  for (const url of ['https://exemple.fr/', 'https://exemple.fr/updates/%2e%2e/x', 'https://api.exemple.fr/entracte', 'https://api.exemple.fr/security/../entracte', 'https://api.exemple.fr/security%2f..%2fentracte',
    'http://auth.exemple.fr/', 'https://auth.exemple.fr:8443/', 'https://auth.exemple.fr@evil.fr/', 'file:///etc/passwd']) assert.throws(demande(url), /adresse non autorisée/, url)
  assert.throws(demande('https://auth.exemple.fr/', { methode: 'DELETE' }), /méthode/)
  for (const nom of ['Origin', 'Cookie', 'Host']) assert.throws(demande('https://auth.exemple.fr/', { enTetes: [[nom, 'x']] }), /en-tête/)
})

test('la liste du partage donne la taille réelle des écrans et marque le principal', () => {
  const ecrans = [{ id: 7, label: 'DP-1', size: { width: 1920, height: 1080 }, scaleFactor: 1.5 }, { id: 8, label: '', size: { width: 1280, height: 720 }, scaleFactor: 1 }]
  const sources = [{ id: 'screen:1:0', name: 'Screen 1', display_id: '7' }, { id: 'screen:2:0', name: 'Screen 2', display_id: '8' }, { id: 'screen:3:0', name: 'Screen 3', display_id: '' }, { id: 'window:9:0', name: 'Éditeur', display_id: '' }]
  assert.deepEqual(descriptionSources(sources, ecrans, 7).map((s) => [s.kind, s.title, s.width, s.height]), [
    ['screen', 'DP-1 (principal)', 2880, 1620], ['screen', 'Écran 2', 1280, 720], ['screen', 'Screen 3', 0, 0], ['window', 'Éditeur', 0, 0],
  ])
})

test('un téléchargement reste dans son dossier et ne remplace aucun fichier', (t) => {
  assert.equal(nomPropre('../../.bashrc'), '_.._.bashrc')
  assert.equal(nomPropre('Film: la suite / 2?.mkv'), 'Film_ la suite _ 2_.mkv')
  assert.equal(nomPropre('  ..  '), 'fichier')
  const dossier = mkdtempSync(join(tmpdir(), 'plbls-linux-'))
  t.after(() => rmSync(dossier, { recursive: true }))
  assert.equal(cheminLibre(dossier, 'film.mkv'), join(dossier, 'film.mkv'))
  writeFileSync(join(dossier, 'film.mkv'), '')
  assert.equal(cheminLibre(dossier, 'film.mkv', [join(dossier, 'film (1).mkv')]), join(dossier, 'film (2).mkv'))
})
