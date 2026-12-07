import { test } from 'node:test'
import assert from 'node:assert/strict'
import { ajouterSection, ordonner, titreSection } from './changelog.mjs'

const BASE = '# Changelog\n\nIntro.\n\n## Non publié\n\n## api 0.1.0 / applis 0.1.0 - 2026-01-01\n\n- [x] Ancien.\n'

test('la section de la PR de version se place sous « Non publié », au-dessus de la précédente', () => {
  const titre = titreSection({ api: '0.2.0', app: '0.3.0', ui: '1.0.0' }, '2026-02-01')
  assert.equal(titre, '## api 0.2.0 / applis 0.3.0 - 2026-02-01')
  assert.equal(ajouterSection(BASE, titre, ['- [x] A.\n', '- [x] B.']),
    '# Changelog\n\nIntro.\n\n## Non publié\n\n## api 0.2.0 / applis 0.3.0 - 2026-02-01\n\n- [x] A.\n- [x] B.\n\n## api 0.1.0 / applis 0.1.0 - 2026-01-01\n\n- [x] Ancien.\n')
})

test('les lignes de « Non publié » restent au-dessus, sans entrée rien ne change', () => {
  const texte = BASE.replace('## Non publié\n', '## Non publié\n\n- [ ] En cours.\n')
  assert.equal(ajouterSection(texte, '## T', []), texte)
  assert.match(ajouterSection(texte, '## T', ['- [x] A.']), /## Non publié\n\n- \[ \] En cours\.\n\n## T\n\n- \[x\] A\.\n\n## api 0\.1\.0/)
  assert.equal(ajouterSection('# C\n\n## Non publié\n', '## T', ['- [x] A.']), '# C\n\n## Non publié\n\n## T\n\n- [x] A.\n')
})

test('sans section « Non publié », le regroupement échoue', () => {
  assert.throws(() => ajouterSection('# Changelog\n', '## T', ['- [x] A.']), /Non publié/)
})

test('les entrées suivent l ordre d arrivée, les inconnues à la fin par nom', () => {
  assert.deepEqual(ordonner(['c.md', 'z.md', 'a.md', 'b.md'], ['b.md', 'c.md', 'a.md']), ['b.md', 'c.md', 'a.md', 'z.md'])
})
