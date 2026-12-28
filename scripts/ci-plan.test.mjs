import { test } from 'node:test'
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { cp, mkdtemp, mkdir, readFile, rm, writeFile } from 'node:fs/promises'
import { existsSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { IMAGES } from './ci-plan.mjs'

const racine = fileURLToPath(new URL('..', import.meta.url))
const VERSIONS = JSON.parse(await readFile(join(racine, '.version'), 'utf8'))
const PREFIXES = { api: 'estompe-api', app: 'estompe-app' }

async function depot(t, base = {}) {
  const dir = await mkdtemp(join(tmpdir(), 'plbls-plan-'))
  t.after(() => rm(dir, { recursive: true }))
  const git = (...args) => execFileSync('git', args, { cwd: dir, encoding: 'utf8' }).trim()
  const ecrire = async (fichiers) => {
    for (const [fichier, contenu] of Object.entries(fichiers)) {
      await mkdir(join(dir, dirname(fichier)), { recursive: true })
      await writeFile(join(dir, fichier), contenu)
    }
    git('add', '.')
    git('commit', '-qm', 'modification')
  }
  git('init', '-q', '-b', 'main')
  git('config', 'user.email', 'test@plbls.fr')
  git('config', 'user.name', 'test')
  for (const f of ['ci-plan.mjs', 'estompe/version.mjs', 'estompe/paquets-cargo.sh']) await cp(join(racine, 'scripts', f), join(dir, 'scripts', f))
  await ecrire({
    '.version': JSON.stringify(VERSIONS), 'api/estompe/core/Cargo.toml': 'name = "estompe-core"\n', 'api/estompe/blocks/x/Cargo.toml': 'name = "estompe-block-x"\n', ...base,
  })
  const plan = async (mode, ref = '') => {
    await writeFile(join(dir, '.sortie'), '')
    execFileSync('node', ['scripts/ci-plan.mjs', mode], { cwd: dir, env: { ...process.env, GITHUB_REF: ref, GITHUB_OUTPUT: join(dir, '.sortie') }, stdio: ['ignore', 'ignore', 'pipe'] })
    return JSON.parse((await readFile(join(dir, '.sortie'), 'utf8')).replace(/^plan=/, ''))
  }
  return { git, ecrire, plan }
}

async function planPr(t, ...fichiers) {
  const { git, ecrire, plan } = await depot(t)
  git('switch', '-qc', 'branche')
  await ecrire(Object.fromEntries(fichiers.map((f) => [f, 'modifié\n'])))
  git('switch', '-q', 'main')
  git('merge', '-q', '--no-ff', '-m', 'fusion', 'branche')
  return plan('pr')
}

const noms = (plan) => plan.tests.map((x) => x.nom)

test('chaque Dockerfile du dépôt a son image, sauf le front web et l’image de job', () => {
  const fichiers = execFileSync('git', ['ls-files', '*Dockerfile'], { cwd: racine, encoding: 'utf8' }).trim().split('\n')
  const attendus = fichiers.filter((f) => !['web/estompe/plateforme/Dockerfile', 'deploy/estompe/ci/Dockerfile'].includes(f))
  assert.deepEqual(Object.values(IMAGES).map((i) => i.dockerfile).sort(), attendus.sort())
  for (const { dockerfile } of Object.values(IMAGES)) assert.ok(existsSync(join(racine, dockerfile)))
})

test('une PR qui touche un service ne teste que lui, sans construire d’image', async (t) => {
  const plan = await planPr(t, 'api/regie/src/main.rs')
  assert.deepEqual(plan.tests, [{ nom: 'services', paquets: '-p commun -p regie' }])
  assert.deepEqual([plan.rust, plan.front, plan.e2e, plan.tauri, plan.virage, plan.changelog], [true, false, false, false, false, false])
  assert.deepEqual(plan.images, [])
})

test('un Dockerfile modifié fait construire son image seulement', async (t) => {
  const plan = await planPr(t, 'api/regie/Dockerfile')
  assert.deepEqual(plan.images.map((i) => i.nom), ['regie'])
})

test('le code commun fait tester tous les services', async (t) => {
  const plan = await planPr(t, 'api/commun/src/lib.rs')
  assert.deepEqual(noms(plan), ['services', 'entracte-sablier'])
  assert.match(plan.tests[0].paquets, /-p auth-gateway .*-p aegis .*-p grenier/)
})

test('le front d’Estompe lance ses e2e et exige un changelog', async (t) => {
  const plan = await planPr(t, 'web/estompe/src/app.ts')
  assert.deepEqual([plan.front, plan.e2e, plan.e2e_sections, plan.e2e_vigie, plan.changelog], [true, true, true, false, true])
  assert.deepEqual(plan.espaces, ['web/estompe'])
  assert.deepEqual(noms(plan), [])
})

test('une documentation seule ne lance que le lint', async (t) => {
  const plan = await planPr(t, 'docs/regie/README.md', 'api/regie/README.md')
  assert.deepEqual([plan.lint, plan.front, plan.rust, plan.e2e, plan.espaces.length, plan.tests.length], [true, true, false, false, 0, 0])
})

test('modifier la CI ou demander un contrôle complet lance tout', async (t) => {
  const pr = await planPr(t, '.github/workflows/ci.yml')
  const { plan } = await depot(t)
  for (const p of [pr, await plan('complet')]) {
    assert.deepEqual(noms(p), ['estompe', 'services', 'entracte-sablier'])
    assert.equal(p.tests[0].paquets, '-p estompe-core -p estompe-block-x')
    assert.ok(p.rust && p.lint && p.front && p.e2e && p.tauri && p.virage)
    assert.deepEqual(p.images, [])
  }
})

test('la PR de version ne prépare que les éléments sans tag', async (t) => {
  const { git, plan } = await depot(t)
  for (const [cle, v] of Object.entries(VERSIONS)) if (!['api', 'regie'].includes(cle)) git('tag', `${PREFIXES[cle] ?? cle}-v${v}`)
  const p = await plan('livraison', 'refs/heads/ci/version')
  assert.deepEqual(p.images.map((i) => i.nom).sort(), ['estompe', 'estompe-dictee', 'regie'])
  assert.deepEqual([p.app, p.virage, p.version], ['', '', ''])
})

test('le tag reprend l’image de la PR de version, et une source modifiée en demande une autre', async (t) => {
  const { git, ecrire, plan } = await depot(t, { 'api/regie/src/main.rs': 'un', 'api/vigie/src/main.rs': 'un' })
  const image = (p) => p.images.find((i) => i.nom === 'regie').candidat
  const prepare = image(await plan('livraison', 'refs/heads/ci/version'))
  await ecrire({ 'api/vigie/src/main.rs': 'deux' })
  git('tag', `regie-v${VERSIONS.regie}`)
  const tag = await plan('livraison', `refs/tags/regie-v${VERSIONS.regie}`)
  assert.equal(image(tag), prepare)
  assert.deepEqual([tag.version, tag.composant, tag.images.length], [VERSIONS.regie, 'regie', 1])
  await ecrire({ 'api/regie/src/main.rs': 'deux' })
  assert.notEqual(image(await plan('livraison', `refs/tags/regie-v${VERSIONS.regie}`)), prepare)
})

test('l’app et Virage changent de candidat avec leur version', async (t) => {
  const { ecrire, plan } = await depot(t)
  const avant = await plan('livraison', 'refs/heads/ci/version')
  await ecrire({ '.version': JSON.stringify({ ...VERSIONS, app: '99.0.0' }) })
  const apres = await plan('livraison', 'refs/heads/ci/version')
  assert.match(avant.app, /^candidat-[0-9a-f]{20}$/)
  assert.notEqual(apres.app, avant.app)
  assert.equal(apres.virage, avant.virage)
})

test('un tag inconnu ou d’une autre version est refusé', async (t) => {
  const { plan } = await depot(t)
  await assert.rejects(plan('livraison', 'refs/tags/inconnu-v1.0.0'))
  await assert.rejects(plan('livraison', 'refs/tags/regie-v99.0.0'))
})
