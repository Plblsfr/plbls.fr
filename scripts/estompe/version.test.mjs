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

test('une fusion qui touche api/quai ou api/commun monte la version de quai, pas un fichier .md', () => {
  assert.deepEqual(concerned(['api/quai/src/main.rs']), ['quai'])
  assert.ok(concerned(['api/commun/src/lib.rs']).includes('quai'))
  assert.deepEqual(concerned(['api/quai/README.md']), [])
})

test('les écrans partagés de Quai montent la version des applis et de quai, qui les embarquent', () => {
  assert.deepEqual(concerned(['packages/quai-ui/src/QuaiVue.svelte']), ['app', 'quai'])
  assert.deepEqual(concerned(['web/quai-console/src/App.svelte']), ['quai'])
  assert.deepEqual(concerned(['web/quai-console/README.md', 'packages/quai-ui/README.md']), ['app'])
  assert.deepEqual(nextVersions({ app: '1.2.0', quai: '0.3.1' }, 'Merge pull request #1 from Plblsfr/fix/console', ['web/quai-console/src/main.ts']), { app: '1.2.0', quai: '0.3.2' })
})

test('quai suit les règles de version des services : fix/ en patch, feat/ en minor depuis 0.0.0 s il manque', () => {
  const r = nextVersions({ api: '0.94.1', quai: '0.1.0' }, 'Merge pull request #1 from Plblsfr/fix/quai', ['api/quai/src/main.rs'])
  assert.deepEqual(r, { api: '0.94.1', quai: '0.1.1' })
  assert.equal(nextVersions({}, 'Merge pull request #1 from Plblsfr/feat/quai', ['api/quai/src/main.rs']).quai, '0.1.0')
})

test('griffon est un service : api/griffon monte sa version, depuis 0.0.0 s il manque à .version', () => {
  assert.deepEqual(concerned(['api/griffon/src/notes.rs']), ['griffon'])
  assert.ok(concerned(['api/commun/src/lib.rs']).includes('griffon'))
  assert.deepEqual(nextVersions({ app: '1.0.0' }, 'Merge pull request #2 from Plblsfr/feat/griffon', ['api/griffon/src/notes.rs']), { app: '1.0.0', griffon: '0.1.0' })
})
