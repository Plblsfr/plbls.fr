import { test } from 'node:test'
import assert from 'node:assert/strict'
import { description, erreursLivraison, note, ordre, preparation, role } from './livraison.mjs'

const compose = (image, variables, suite = '') => ({ chemin: `deploy/x/docker-compose.${image}.yml`, texte: `services:\n  ${image}:\n    image: exemple.fr/p/${image}:\${TAG:-latest}\n    environment:\n${variables.map((v) => `      - ${v}\n`).join('')}${suite}` })
const etat = (composes, env = '', fiches = '') => ({ composes, env, fiches })

test('préparer : compose à recopier et variables sans valeur dans plbls.env', () => {
  const avant = etat({ aegis: compose('aegis', []), livekit: compose('livekit', [], 'x: ${TURN:-a}'), regie: compose('regie', ['JETON']), vieux: compose('vieux', []), web: compose('web', []) })
  const apres = etat({ aegis: compose('aegis', ['JETON', 'URL_CONNUE']), livekit: compose('livekit', [], 'x: ${TURN:?requis}'), neuf: compose('neuf', ['CLE']), regie: compose('regie', ['JETON']), web: compose('web', [], '      A: ${A:-}') }, 'URL_CONNUE=x\nVIDE=\n')
  assert.deepEqual(preparation(avant, apres, '# Clé du neuf. Détail.\nCLE=\n', 'https://exemple.fr'), [
    '- [ ] `aegis` : recopier son [compose](https://exemple.fr/deploy/x/docker-compose.aegis.yml), puis renseigner :\n  - `JETON` : même valeur que dans `regie`',
    '- [ ] `livekit` : recopier son [compose](https://exemple.fr/deploy/x/docker-compose.livekit.yml), puis renseigner :\n  - `TURN`',
    '- [ ] `neuf` : créer la ressource avec son [compose](https://exemple.fr/deploy/x/docker-compose.neuf.yml), puis renseigner :\n  - `CLE` : Clé du neuf',
    '- [ ] `vieux` : supprimer la ressource',
    '- [ ] `web` : recopier son [compose](https://exemple.fr/deploy/x/docker-compose.web.yml)',
  ])
  assert.deepEqual(preparation(avant, avant, ''), [])
})

test('préparer : un service passé en env_file tire ses variables de variables.toml', () => {
  const charge = { chemin: 'deploy/x/docker-compose.x-api.yml', texte: 'services:\n  x-api:\n    image: exemple.fr/p/x:${X_TAG:-latest}\n    env_file: .env\n' }
  const fiche = (nom, service = 'x') => `[${nom}]\nrole = "Rôle"\nservices = ["${service}"]\n`
  const fiches = ['CONNUE', 'X_TAG', 'REGLAGE', 'VIDE'].map((n) => fiche(n)).join('') + fiche('AUTRE', 'y')
  const avant = etat({ 'x-api': compose('x-api', ['CONNUE']) })
  const apres = etat({ 'x-api': charge }, 'REGLAGE=1\nVIDE=\n', fiches)
  const recopier = '- [ ] `x-api` : recopier son compose `deploy/x/docker-compose.x-api.yml`'
  assert.deepEqual(preparation(avant, apres, ''), [recopier])
  assert.deepEqual(preparation(avant, { ...apres, fiches: fiches + fiche('CLE') }, ''), [`${recopier}, puis renseigner :\n  - \`CLE\``])
  assert.deepEqual(preparation(apres, { ...apres, fiches: fiches + fiche('CLE') }, ''), ['- [ ] `x-api` : renseigner :\n  - `CLE`'])
})

test('le rôle d’une variable est la première phrase de son commentaire', () => {
  assert.equal(role('A', '# Adresse de X. Jamais Y.\nA=\n'), 'Adresse de X')
  assert.equal(role('B', 'A=\nB=\n'), '')
  assert.equal(role('C', '# Autre\nA=\n'), '')
})

test('déployer : aegis d’abord, web en dernier, les autres ensemble, compose modifié compris', () => {
  const noms = ['aegis', 'web', 'regie', 'sablier', 'tirelire']
  const avant = etat(Object.fromEntries(noms.map((n) => [n, compose(n, [])])))
  const apres = etat({ ...avant.composes, regie: compose('regie', ['X']) })
  const composants = [['web', '2.0.0'], ['aegis', '1.1.0'], ['sablier', '1.2.0']].map(([nom, version]) => ({ nom, version, images: [nom] }))
  assert.deepEqual(ordre(avant, apres, composants), ['- [ ] `aegis` 1.1.0', '- [ ] Ensemble : `regie`, `sablier` 1.2.0', '- [ ] `web` 2.0.0'])
})

test('la note garde trois éléments à la une, les suivants passent en nouveautés', () => {
  const une = [1, 2, 3, 4].map((n) => ({ rubrique: 'highlights', texte: `S : ${n}` }))
  const n = note('1.0.0', [{ note: une }, { note: [{ rubrique: 'fixes', texte: 'S : f' }] }])
  assert.equal(n.highlights.length, 3)
  assert.deepEqual([n.new, n.improvements, n.fixes], [['S : 4'], [], ['S : f']])
})

const complete = description({
  section: '## T\n\n### Nouveautés\n\n- [x] Sondages. Plusieurs réponses. Non vérifié : téléphone.\n', version: '1.2.0', composants: [{ nom: 'aegis', version: '1.1.0' }],
  entrees: [{ note: [{ rubrique: 'new', texte: 'Sondages : plusieurs réponses.' }], deploiement: [{ moment: 'Après', texte: 'copier\n  ```sh\n  ## a\n  ```' }, { moment: 'Avant', texte: 'ouvrir le port' }] }],
  preparer: ['- [ ] `aegis` : x'], deployer: ['- [ ] `aegis` 1.1.0'],
})

test('la description a ses trois parties dans l’ordre et passe le contrôle', () => {
  assert.match(complete, /^## Changelog\n\n### Nouveautés\n\n- \*\*Sondages\.\*\* Plusieurs réponses\.\n\nVersions : aegis 1\.1\.0\n\n## Note de version \(JSON\)\n\n```json\n\{\n {2}"version": "1\.2\.0"/)
  assert.match(complete, /### 1\. Préparer\n\n- \[ \] `aegis` : x\n- \[ \] Ouvrir le port\n\n### 2\..*\n\n- \[ \] `aegis` 1\.1\.0\n\n### 3\. Finir\n\n- \[ \] Copier\n {2}```sh\n {2}## a\n {2}```\n- \[ \] Importer la note/)
  assert.deepEqual(erreursLivraison(complete), [])
  assert.deepEqual(erreursLivraison(complete.replaceAll('\n', '\r\n').replaceAll('- [ ]', '- [x]')), [])
  assert.deepEqual(erreursLivraison(description({ section: '', version: '1.0.0', entrees: [], composants: [], preparer: [], deployer: [] })), [])
})

test('une description de livraison hors format est refusée', () => {
  const cas = [
    [undefined, /sections attendues/],
    ['Livraison', /sections attendues/],
    [complete.replace('## Déploiement', '## Suite'), /sections attendues/],
    [complete.replace('"version": "1.2.0",', '"version": "1.2",'), /X\.Y\.Z/],
    [complete.replace('"new": [', '"new": '), /```json/],
    [complete.replace('plusieurs réponses."', `${'a'.repeat(140)}"`), /140 caractères/],
    [complete.replace('### 1. Préparer', '### Avant'), /étapes de déploiement/],
    [complete.replace('- [ ] `aegis` 1.1.0', 'aegis'), /cases à cocher/],
    [complete.replace('- **Sondages.** Plusieurs réponses.', ''), /changelog vide/],
  ]
  for (const [texte, raison] of cas) assert.match(erreursLivraison(texte).join('\n'), raison)
})
