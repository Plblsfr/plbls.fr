import { test } from 'node:test'
import assert from 'node:assert/strict'
import { concerned, nextVersions } from './version.mjs'

test('tanière monte avec son API et son front', () => {
  assert.deepEqual(concerned(['api/taniere/src/main.rs', 'web/taniere/src/App.svelte']), ['taniere'])
})

test('vigie monte avec son API et son front', () => {
  assert.deepEqual(concerned(['api/vigie/src/sondes.rs', 'web/vigie/src/App.svelte']), ['vigie'])
})

test('virage monte avec son appli, depuis 0.0.0 s il manque à .version', () => {
  const appli = ['apps/virage/android/app/build.gradle.kts']
  assert.deepEqual(concerned([...appli, 'docs/virage/README.md']), ['virage'])
  assert.deepEqual(nextVersions({ app: '1.0.0' }, 'Merge pull request #4 from Plblsfr/feat/virage-voix', appli), { app: '1.0.0', virage: '0.1.0' })
  assert.deepEqual(nextVersions({ virage: '0.1.0' }, 'Merge pull request #5 from Plblsfr/fix/virage-voix', appli), { virage: '0.1.1' })
})

test('tirelire est un service : api/tirelire monte sa version, depuis 0.0.0 s il manque à .version', () => {
  assert.deepEqual(concerned(['api/tirelire/src/notes.rs']), ['tirelire'])
  assert.ok(concerned(['api/commun/src/lib.rs']).includes('tirelire'))
  assert.deepEqual(nextVersions({ app: '1.0.0' }, 'Merge pull request #2 from Plblsfr/feat/tirelire', ['api/tirelire/src/notes.rs']), { app: '1.0.0', tirelire: '0.1.0' })
})

test('pellicule est un service : api/pellicule monte sa version', () => {
  assert.deepEqual(concerned(['api/pellicule/src/medias.rs']), ['pellicule'])
  assert.deepEqual(nextVersions({ pellicule: '1.0.0' }, 'Merge pull request #3 from Plblsfr/feat/pellicule-api', ['api/pellicule/src/medias.rs']), { pellicule: '1.1.0' })
})

test('escale est un service : api/escale monte sa version, depuis 0.0.0 s il manque à .version', () => {
  assert.deepEqual(concerned(['api/escale/src/voyages.rs']), ['escale'])
  assert.ok(concerned(['api/commun/src/lib.rs']).includes('escale'))
  assert.deepEqual(nextVersions({ app: '1.0.0' }, 'Merge pull request #3 from Plblsfr/feat/service-escale', ['api/escale/src/voyages.rs']), { app: '1.0.0', escale: '0.1.0' })
})

test('une image de la stack média monte avec ses réglages, pas avec les composes', () => {
  assert.deepEqual(concerned(['deploy/medias/recyclarr/recyclarr.yml', 'deploy/medias/cross-seed/Dockerfile']), ['recyclarr', 'cross-seed'])
  assert.deepEqual(concerned(['deploy/medias/recyclarr.yml']), [])
  assert.deepEqual(concerned(['deploy/socle/keycloak/login/theme.properties', 'deploy/socle/keycloak.yml']), ['keycloak'])
})
