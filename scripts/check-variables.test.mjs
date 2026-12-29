import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { lireVariables, nomCourt, sources, verifier } from './check-variables.mjs'

const fiche = (nom, services, suite = '') => `[${nom}]\nrole = "Rôle"\nservices = ${JSON.stringify(services).replaceAll(',', ', ')}\n${suite}\n`
const depot = {
  env: { AEGIS_URL: 'x', ENTRACTE_CHEMINS: '' },
  services: ['aegis', 'entracte', 'security'],
  libres: [],
  lecteurs: new Map([['AEGIS_TOKEN_ENTRACTE', new Set(['aegis', 'entracte'])], ['RUST_LOG', new Set(['aegis'])], ['MEDIAS_NETWORK', new Set(['entracte'])]]),
  avecDefaut: new Set(),
  obligatoires: new Set(['MEDIAS_NETWORK']),
  exemples: new Map([['AEGIS_TOKEN_ENTRACTE', '${{vault}}'], ['MEDIAS_NETWORK', '']]),
  code: new Map([['AEGIS_URL', new Set(['entracte'])]]),
}
const juste = {
  AEGIS_URL: fiche('AEGIS_URL', ['entracte', 'security']),
  ENTRACTE_CHEMINS: fiche('ENTRACTE_CHEMINS', ['entracte'], 'facultative = true'),
  AEGIS_TOKEN_ENTRACTE: fiche('AEGIS_TOKEN_ENTRACTE', ['aegis', 'entracte'], 'secret = true'),
  RUST_LOG: fiche('RUST_LOG', ['aegis'], 'facultative = true'),
  MEDIAS_NETWORK: fiche('MEDIAS_NETWORK', ['entracte']),
}
const erreurs = (change = {}) => verifier(lireVariables(Object.values({ ...juste, ...change }).join('\n')), depot)

test('variables.toml correspond au dépôt', () => {
  assert.deepEqual(verifier(lireVariables(readFileSync(new URL('../variables.toml', import.meta.url), 'utf8')), sources()), [])
})

test('refuse une variable oubliée ou retirée du dépôt', () => {
  assert.deepEqual(erreurs(), [])
  assert.deepEqual(erreurs({ RUST_LOG: '' }), ['RUST_LOG : absente de variables.toml'])
  assert.deepEqual(erreurs({ X: fiche('ANCIENNE', []) }), ['ANCIENNE : plus utilisée, à retirer de variables.toml'])
})

test('refuse un service oublié, en trop ou inconnu', () => {
  assert.deepEqual(erreurs({ AEGIS_URL: fiche('AEGIS_URL', ['security']) }), ['AEGIS_URL : lue aussi par entracte'])
  assert.deepEqual(erreurs({ RUST_LOG: fiche('RUST_LOG', ['aegis', 'security'], 'facultative = true') }), ['RUST_LOG : pas transmise par le compose de security'])
  assert.deepEqual(erreurs({ AEGIS_URL: fiche('AEGIS_URL', ['entracte', 'inconnu']) }), ['AEGIS_URL : service inconnu : inconnu'])
})

test('un service en env_file reçoit toute sa ressource : son compose ne dit pas ce qu’il lit', () => {
  const fiches = lireVariables(Object.values({ ...juste, RUST_LOG: fiche('RUST_LOG', ['aegis', 'security'], 'facultative = true') }).join('\n'))
  assert.deepEqual(verifier(fiches, { ...depot, libres: ['security'] }), [])
})

test('refuse un secret dans plbls.env et une variable facultative mal indiquée', () => {
  assert.deepEqual(erreurs({ AEGIS_URL: fiche('AEGIS_URL', ['entracte'], 'secret = true') }), ['AEGIS_URL : écrite dans plbls.env, donc pas secrète'])
  assert.deepEqual(erreurs({ MEDIAS_NETWORK: fiche('MEDIAS_NETWORK', ['entracte'], 'facultative = true') }), ['MEDIAS_NETWORK : retirer facultative = true'])
  assert.deepEqual(erreurs({ RUST_LOG: fiche('RUST_LOG', ['aegis']) }), ['RUST_LOG : ajouter facultative = true'])
})

test('refuse une valeur, un doublon et une fiche incomplète', () => {
  assert.throws(() => lireVariables(fiche('A_B', [], 'valeur = "x"')), /champ inconnu/)
  assert.throws(() => lireVariables(fiche('A_B', []) + fiche('A_B', [])), /écrite deux fois/)
  assert.throws(() => lireVariables(fiche('A_B', [], 'rotation_jours = 30')), /rotation_jours/)
  assert.equal(lireVariables(fiche('A_B', [], 'externe = true')).get('A_B').externe, true)
  assert.throws(() => lireVariables(fiche('A_B', [], 'secret = true\nrotation_jours = 30\nperte = "Tout"')), /rotation_jours/)
  assert.throws(() => lireVariables(fiche('A_B', [], 'secret = true\nrotation_jours = 0')), /champ inconnu/)
  assert.equal(lireVariables(fiche('A_B', [], 'secret = true\nrotation_jours = 30')).get('A_B').rotation_jours, 30)
  assert.throws(() => lireVariables('[A_B]\nrole = "Rôle"\n'), /obligatoires/)
})

test('nomme les services comme Tanière', () => {
  assert.deepEqual(['auth-gateway', 'estompe-api', 'taniere'].map(nomCourt), ['security', 'estompe', 'taniere'])
})
