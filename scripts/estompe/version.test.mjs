import { test } from 'node:test'
import assert from 'node:assert/strict'
import { concerned, nextVersions } from './version.mjs'

test('vigie monte avec son API et son front', () => {
  assert.deepEqual(concerned(['api/vigie/src/sondes.rs', 'web/vigie/src/App.svelte']), ['vigie'])
})

test('griffon est un service : api/griffon monte sa version, depuis 0.0.0 s il manque à .version', () => {
  assert.deepEqual(concerned(['api/griffon/src/notes.rs']), ['griffon'])
  assert.ok(concerned(['api/commun/src/lib.rs']).includes('griffon'))
  assert.deepEqual(nextVersions({ app: '1.0.0' }, 'Merge pull request #2 from Plblsfr/feat/griffon', ['api/griffon/src/notes.rs']), { app: '1.0.0', griffon: '0.1.0' })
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
