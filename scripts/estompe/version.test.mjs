import { test } from 'node:test'
import assert from 'node:assert/strict'
import { concerned, fusionnerNotes, nextVersions } from './version.mjs'

const vide = (version) => ({ version, date: '2026-11-01', new: [], fixes: [] })
const texte = (version) => ({ version, date: '2026-11-02', new: ['Nouveauté'], fixes: [] })

test('une entrée sans texte est créée pour la version applis courante', () => {
  const r = fusionnerNotes([texte('0.126.0')], [], '0.126.1', '2026-11-29')
  assert.deepEqual(r[0], { version: '0.126.1', date: '2026-11-29', new: [], fixes: [] })
  assert.equal(r[0].version, '0.126.1')
  assert.deepEqual(r.map((e) => e.version), ['0.126.1', '0.126.0'])
})

test('le texte saisi dans la PR de version est gardé', () => {
  const r = fusionnerNotes([vide('0.126.1')], [texte('0.126.1')], '0.126.1', '2026-11-29')
  assert.deepEqual(r, [{ version: '0.126.1', date: '2026-11-02', new: ['Nouveauté'], fixes: [] }])
})

test('un texte déjà présent sur main n est pas écrasé par la PR', () => {
  const sur = { version: '0.126.1', date: '2026-11-01', new: ['Sur main'], fixes: [] }
  const r = fusionnerNotes([sur], [texte('0.126.1')], '0.126.1', '2026-11-29')
  assert.deepEqual(r, [sur])
})

test('les entrées vides d anciennes versions sont retirées, les versions triées du plus récent au plus ancien', () => {
  const r = fusionnerNotes([vide('0.127.0'), texte('0.126.0'), texte('0.9.0'), texte('0.10.0')], [], '0.128.0', '2026-11-29')
  assert.deepEqual(r.map((e) => e.version), ['0.128.0', '0.126.0', '0.10.0', '0.9.0'])
})

test('une fusion sans nouveau texte ne change rien à une entrée déjà existante', () => {
  const base = [texte('0.126.1'), texte('0.126.0')]
  assert.deepEqual(fusionnerNotes(base, [], '0.126.1', '2026-11-29'), base)
})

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
