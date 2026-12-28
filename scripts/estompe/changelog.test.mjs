import { test } from 'node:test'
import assert from 'node:assert/strict'
import { regrouper, sectionEnAttente, titreSection } from './changelog.mjs'

const BASE = '# Changelog\n\nIntro.\n\n## Non publié\n\n## api 0.1.0 / applis 0.1.0 - 2026-01-01\n\n- [x] Ancien.\n'
const A = { niveau: 'patch', texte: '- [x] A.\n' }
const B = { niveau: 'minor', texte: '- [x] B.' }

test('la section de la livraison se place sous « Non publié », nouveautés puis corrections', () => {
  const titre = titreSection({ api: '0.2.0', app: '0.3.0', ui: '1.0.0' }, '2026-02-01')
  assert.equal(titre, '## api 0.2.0 / applis 0.3.0 - 2026-02-01')
  assert.equal(regrouper(BASE, BASE, titre, [A, B]),
    '# Changelog\n\nIntro.\n\n## Non publié\n\n## api 0.2.0 / applis 0.3.0 - 2026-02-01\n\n### Nouveautés\n\n- [x] B.\n\n### Corrections\n\n- [x] A.\n\n## api 0.1.0 / applis 0.1.0 - 2026-01-01\n\n- [x] Ancien.\n')
})

test('une fusion arrivée pendant la PR remplace la section en attente, sans toucher aux sections livrées', () => {
  const premier = regrouper(BASE, BASE, '## T1', [A])
  assert.equal(regrouper(premier, BASE, '## T2', [A, B]), regrouper(BASE, BASE, '## T2', [A, B]))
  assert.equal(regrouper(premier, BASE, '## T1', [A]), premier)
  assert.match(regrouper(premier, premier, '## T2', [B]), /## T2\n\n### Nouveautés\n\n- \[x\] B\.\n\n## T1\n/)
})

test('la section en attente est celle que main n a pas encore', () => {
  assert.equal(sectionEnAttente(BASE, BASE), '')
  assert.match(sectionEnAttente(regrouper(BASE, BASE, '## T', [A]), BASE), /^## T\n\n### Corrections\n\n- \[x\] A\.\n/)
})

test('les lignes de « Non publié » restent au-dessus, sans entrée rien ne change', () => {
  const texte = BASE.replace('## Non publié\n', '## Non publié\n\n- [ ] En cours.\n')
  assert.equal(regrouper(texte, texte, '## T', []), texte)
  assert.match(regrouper(texte, texte, '## T', [A]), /## Non publié\n\n- \[ \] En cours\.\n\n## T\n\n### Corrections\n\n- \[x\] A\.\n\n## api 0\.1\.0/)
})

test('sans section « Non publié », le regroupement échoue', () => {
  assert.throws(() => regrouper('# Changelog\n', BASE, '## T', [A]), /Non publié/)
})
