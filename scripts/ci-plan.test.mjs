import { test } from 'node:test'
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { cp, mkdtemp, mkdir, readFile, rm, writeFile } from 'node:fs/promises'
import { existsSync, readdirSync, statSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { IMAGES, PLATEFORMES } from './ci-plan.mjs'
import { MEDIAS, SERVICES_RUST } from './estompe/version.mjs'

const racine = fileURLToPath(new URL('..', import.meta.url))
const VERSIONS = { ...Object.fromEntries([...SERVICES_RUST, ...MEDIAS].map((s) => [s, '0.0.0'])), ...JSON.parse(await readFile(join(racine, '.version'), 'utf8')) }
const SCRIPTS_NATIFS = execFileSync('git', ['ls-files', '-co', '--exclude-standard', 'apps/*/*/ci/*.sh'], { cwd: racine, encoding: 'utf8' }).trim().split('\n')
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
  for (const f of ['ci-plan.mjs', 'ci-artefact.mjs', 'estompe/version.mjs', 'estompe/paquets-cargo.sh']) await cp(join(racine, 'scripts', f), join(dir, 'scripts', f))
  await ecrire({
    '.version': JSON.stringify(VERSIONS), ...Object.fromEntries(SCRIPTS_NATIFS.map((f) => [f, ''])), 'api/estompe/core/Cargo.toml': 'name = "estompe-core"\n', 'api/estompe/blocks/x/Cargo.toml': 'name = "estompe-block-x"\n', ...base,
  })
  const plan = async (mode) => {
    await writeFile(join(dir, '.sortie'), '')
    execFileSync('node', ['scripts/ci-plan.mjs', mode], { cwd: dir, env: { ...process.env, GH_TOKEN: '', GITHUB_OUTPUT: join(dir, '.sortie') }, stdio: ['ignore', 'ignore', 'pipe'] })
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

const natifs = (plan) => plan.natif.map((n) => `${n.projet}/${n.plateforme}/${n.mode}`)
const noms = (plan) => plan.tests.map((x) => x.nom)

test('chaque Dockerfile du dépôt a son image, sauf l’image de job', () => {
  const fichiers = execFileSync('git', ['ls-files', '*Dockerfile'], { cwd: racine, encoding: 'utf8' }).trim().split('\n')
  const attendus = fichiers.filter((f) => f !== 'deploy/ci/Dockerfile')
  assert.deepEqual(Object.values(IMAGES).map((i) => i.dockerfile).sort(), attendus.sort())
  for (const { dockerfile } of Object.values(IMAGES)) assert.ok(existsSync(join(racine, dockerfile)))
})

test('une PR qui touche un service ne teste que lui, sans construire d’image', async (t) => {
  const plan = await planPr(t, 'api/regie/src/main.rs')
  assert.deepEqual(plan.tests, [{ nom: 'services', paquets: '-p commun -p regie' }])
  assert.deepEqual([plan.rust, plan.front, plan.e2e, plan.natif.length], [true, false, false, 0])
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

test('le front d’Estompe lance ses e2e', async (t) => {
  const plan = await planPr(t, 'web/apps/estompe/lib/api.ts')
  assert.deepEqual([plan.front, plan.e2e, plan.e2e_sections, plan.e2e_vigie], [true, true, true, false])
  assert.deepEqual(plan.espaces, ['web/plbls', 'web/taniere'])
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
    assert.ok(p.rust && p.lint && p.front && p.e2e)
    assert.deepEqual(natifs(p), ['estompe/android/verifier', 'estompe/windows/verifier', 'estompe/linux/verifier', 'virage/android/verifier', 'taniere/android/verifier'])
    assert.deepEqual(p.images, [])
  }
})

test('une app native ne lance que ses plateformes', async (t) => {
  assert.deepEqual(natifs(await planPr(t, 'apps/virage/android/app/build.gradle.kts')), ['virage/android/verifier'])
  assert.deepEqual(natifs(await planPr(t, 'apps/estompe/windows/src-tauri/src/lib.rs')), ['estompe/android/verifier', 'estompe/windows/verifier', 'estompe/linux/verifier'])
})

test('chaque dossier d’app est une plateforme connue avec ses scripts, ou du code partagé', () => {
  for (const f of SCRIPTS_NATIFS) {
    assert.match(f, new RegExp(`^apps/[a-z]+/(${PLATEFORMES.join('|')})/ci/(verifier|construire|essayer)\\.sh$`))
    assert.ok(statSync(join(racine, f)).mode & 0o100, `${f} exécutable`)
  }
  for (const projet of readdirSync(join(racine, 'apps'))) {
    for (const p of readdirSync(join(racine, 'apps', projet)).filter((d) => PLATEFORMES.includes(d))) {
      assert.ok(SCRIPTS_NATIFS.includes(`apps/${projet}/${p}/ci/construire.sh`), `${projet}/${p}`)
    }
  }
})

const etiqueter = (git, sauf) => {
  for (const [cle, v] of Object.entries(VERSIONS)) if (!sauf.includes(cle)) git('tag', `${PREFIXES[cle] ?? cle}-v${v}`)
}

test('la livraison ne prépare que les éléments sans tag', async (t) => {
  const { git, plan } = await depot(t)
  etiqueter(git, ['api', 'regie'])
  const p = await plan('preparer')
  assert.deepEqual(p.images.map((i) => [i.nom, i.version]).sort(), [['estompe', ''], ['estompe-dictee', ''], ['regie', '']])
  assert.deepEqual([p.images_natives, p.natif, p.fichiers, p.archives], [[], [], '', ''])
})

test('l’image web embarque les apps construites avec elle', async (t) => {
  const { git, plan } = await depot(t)
  etiqueter(git, ['app'])
  const p = await plan('preparer')
  assert.deepEqual(natifs(p), ['estompe/android/construire', 'estompe/windows/construire', 'estompe/linux/construire', 'estompe/macos/construire'])
  assert.deepEqual(p.images_natives.map((i) => [i.nom, i.natifs]), [['web', p.natif.map((n) => n.candidat).join(' ')]])
  assert.equal(p.fichiers, p.images_natives[0].natifs)
})

test('main reprend les candidats préparés sur develop, même relancé après les tags, et une source modifiée en demande un autre', async (t) => {
  const { git, ecrire, plan } = await depot(t, { 'api/regie/src/main.rs': 'un', 'api/vigie/src/main.rs': 'un' })
  const candidats = (p) => [...p.images, ...p.images_natives, ...p.natif].map((i) => i.candidat)
  const image = (p) => p.images.find((i) => i.nom === 'regie')
  const prepare = await plan('preparer')
  git('commit', '-q', '--allow-empty', '-m', 'fusion')
  const publie = await plan('publier')
  assert.deepEqual(candidats(publie), candidats(prepare))
  assert.equal(image(publie).version, VERSIONS.regie)
  git('tag', `regie-v${VERSIONS.regie}`)
  assert.deepEqual(image(await plan('publier')), image(publie))
  assert.equal(image(await plan('preparer')), undefined)
  await ecrire({ 'api/vigie/src/main.rs': 'deux' })
  assert.equal(image(await plan('publier')), undefined)
  git('tag', '-d', `regie-v${VERSIONS.regie}`)
  assert.equal(image(await plan('publier')).candidat, image(publie).candidat)
  await ecrire({ 'api/regie/src/main.rs': 'deux' })
  assert.notEqual(image(await plan('publier')).candidat, image(publie).candidat)
})

test('une app change de candidat avec sa version, pas avec celle des autres', async (t) => {
  const { ecrire, plan } = await depot(t)
  const candidat = (p, projet) => p.natif.find((n) => n.projet === projet).candidat
  const avant = await plan('preparer')
  await ecrire({ '.version': JSON.stringify({ ...VERSIONS, app: '99.0.0' }) })
  const apres = await plan('preparer')
  assert.match(candidat(avant, 'estompe'), /^construire-estompe-android-[0-9a-f]{20}$/)
  assert.notEqual(candidat(apres, 'estompe'), candidat(avant, 'estompe'))
  assert.equal(candidat(apres, 'virage'), candidat(avant, 'virage'))
  assert.notEqual(apres.images_natives[0].candidat, avant.images_natives[0].candidat)
})
