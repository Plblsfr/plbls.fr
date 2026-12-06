import { test } from 'node:test'
import assert from 'node:assert/strict'
import { concerned, nextVersions } from './version.mjs'

test('l ancienne clé quai est retirée de .version, api/commun ne la recrée pas', () => {
  assert.ok(!concerned(['api/commun/src/lib.rs']).includes('quai'))
  assert.deepEqual(nextVersions({ app: '1.2.0', quai: '0.3.1' }, 'Merge pull request #1 from Plblsfr/fix/a', ['api/commun/src/lib.rs']).quai, undefined)
})

test('griffon est un service : api/griffon monte sa version, depuis 0.0.0 s il manque à .version', () => {
  assert.deepEqual(concerned(['api/griffon/src/notes.rs']), ['griffon'])
  assert.ok(concerned(['api/commun/src/lib.rs']).includes('griffon'))
  assert.deepEqual(nextVersions({ app: '1.0.0' }, 'Merge pull request #2 from Plblsfr/feat/griffon', ['api/griffon/src/notes.rs']), { app: '1.0.0', griffon: '0.1.0' })
})

test('escale est un service : api/escale monte sa version, depuis 0.0.0 s il manque à .version', () => {
  assert.deepEqual(concerned(['api/escale/src/voyages.rs']), ['escale'])
  assert.ok(concerned(['api/commun/src/lib.rs']).includes('escale'))
  assert.deepEqual(nextVersions({ app: '1.0.0' }, 'Merge pull request #3 from Plblsfr/feat/service-escale', ['api/escale/src/voyages.rs']), { app: '1.0.0', escale: '0.1.0' })
})
