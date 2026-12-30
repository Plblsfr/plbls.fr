import { test } from 'node:test'
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { cp, mkdtemp, mkdir, readFile, rm, writeFile } from 'node:fs/promises'
import { existsSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { aConstruire } from './ci-cadence.mjs'

const racine = fileURLToPath(new URL('..', import.meta.url))
const CADENCE = 'apps/estompe/macos/ci/cadence.json'
const LIBRE = { mandatory: false, minVersion: '' }
const jour = (decalage) => new Date(Date.now() - decalage * 86400e3).toISOString().slice(0, 10)

async function dossier(t) {
  const dir = await mkdtemp(join(tmpdir(), 'plbls-cadence-'))
  t.after(() => rm(dir, { recursive: true }))
  return dir
}

test('une app est refaite après le délai, ou si la mise à jour forcée est plus récente', () => {
  const livree = { version: '1.9.0', date: '2027-01-01', candidat: 'x' }
  assert.equal(aConstruire(livree, 7, LIBRE, '2027-01-07'), false)
  assert.equal(aConstruire(livree, 7, LIBRE, '2027-01-08'), true)
  assert.equal(aConstruire(undefined, 7, LIBRE, '2027-01-01'), true)
  assert.equal(aConstruire(livree, 7, { ...LIBRE, minVersion: '1.9.0' }, '2027-01-02'), false)
  assert.equal(aConstruire(livree, 7, { ...LIBRE, minVersion: '1.10.0' }, '2027-01-02'), true)
  assert.equal(aConstruire(livree, 7, { ...LIBRE, mandatory: true }, '2027-01-02'), true)
})

test('la livraison reprend l’app Mac livrée depuis moins d’une semaine, puis en construit une nouvelle', async (t) => {
  const dir = await dossier(t)
  const git = (...args) => execFileSync('git', args, { cwd: dir, encoding: 'utf8' }).trim()
  const node = (...args) => execFileSync('node', args, { cwd: dir, encoding: 'utf8', env: { ...process.env, GH_TOKEN: '', GITHUB_OUTPUT: '' }, stdio: ['ignore', 'pipe', 'pipe'] })
  const ecrire = async (fichiers) => {
    for (const [f, contenu] of Object.entries(fichiers)) {
      await mkdir(join(dir, dirname(f)), { recursive: true })
      await writeFile(join(dir, f), contenu)
    }
    git('add', '.')
    git('commit', '-qm', 'modification')
  }
  const cadence = (date) => JSON.stringify({ jours: 7, livree: { version: '1.0.0', date, candidat: 'construire-estompe-macos-ancien' } })
  const livree = async () => JSON.parse(await readFile(join(dir, CADENCE), 'utf8')).livree
  const candidats = () => JSON.parse(node('scripts/ci-plan.mjs', 'preparer')).natif.map((n) => n.candidat)
  const publier = () => git('update-ref', 'refs/remotes/origin/main', 'HEAD')

  git('init', '-q', '-b', 'main')
  git('config', 'user.email', 'test@exemple.fr')
  git('config', 'user.name', 'test')
  for (const f of ['ci-cadence.mjs', 'ci-plan.mjs', 'ci-artefact.mjs', 'ci-retention.mjs', 'estompe/version.mjs', 'estompe/update-policy.mjs']) await cp(join(racine, 'scripts', f), join(dir, 'scripts', f))
  await ecrire({
    '.version': '{"app":"1.0.0"}', 'api/estompe/core/updates.json': '{}', [CADENCE]: cadence(jour(6)),
    'apps/estompe/macos/ci/construire.sh': '', 'apps/estompe/windows/ci/construire.sh': '',
  })
  publier()
  await ecrire({ '.version': '{"app":"1.1.0"}' })
  node('scripts/ci-cadence.mjs')
  assert.equal((await livree()).version, '1.0.0')
  const [windows, mac] = candidats()
  assert.match(windows, /^construire-estompe-windows-[0-9a-f]{20}$/)
  assert.equal(mac, 'construire-estompe-macos-ancien')

  git('checkout', '-q', 'HEAD~1')
  await ecrire({ [CADENCE]: cadence(jour(7)) })
  publier()
  node('scripts/ci-cadence.mjs')
  assert.equal((await livree()).version, '1.0.0', 'sans nouvelle version de l’app, rien à construire')
  await ecrire({ '.version': '{"app":"1.1.0"}' })
  node('scripts/ci-cadence.mjs')
  const nouvelle = await livree()
  assert.deepEqual([nouvelle.version, nouvelle.date], ['1.1.0', jour(0)])
  git('add', '.')
  git('commit', '-qm', 'version')
  assert.deepEqual(candidats(), [windows, windows.replace('windows', 'macos')])
  assert.equal(candidats()[1], nouvelle.candidat)
  node('scripts/ci-cadence.mjs')
  assert.equal(git('status', '--porcelain'), '', 'relancé, le même résultat')
})

test('mac.json annonce la version du Mac, latest.json ne la cite que si elle est la même', async (t) => {
  for (const [version, cites] of [['1.0.0', false], ['1.1.0', true]]) {
    const dir = await dossier(t)
    const windows = { signature: 'w', url: 'https://exemple.fr/updates/Estompe_1.1.0_x64-setup.exe' }
    await writeFile(join(dir, 'latest.json'), JSON.stringify({ version: '1.1.0', notes: 'n', platforms: { 'windows-x86_64': windows } }))
    await writeFile(join(dir, `Plbls_${version}.app.tar.gz`), '')
    await writeFile(join(dir, `Plbls_${version}.app.tar.gz.sig`), 'm\n')
    execFileSync('node', [join(racine, 'apps/estompe/macos/scripts/ajouter-latest.mjs'), dir])
    const lire = async (f) => JSON.parse(await readFile(join(dir, f), 'utf8'))
    const mac = { signature: 'm', url: `https://exemple.fr/updates/Plbls_${version}.app.tar.gz` }
    const [latest, macJson] = [await lire('latest.json'), await lire('mac.json')]
    assert.deepEqual([macJson.version, macJson.platforms], [version, { 'darwin-aarch64': mac, 'darwin-x86_64': mac }])
    assert.deepEqual([latest.version, latest.platforms['windows-x86_64'], 'darwin-aarch64' in latest.platforms], ['1.1.0', windows, cites])
  }
})

test('chaque cadence du dépôt a un rythme plus court que la garde des apps', async () => {
  const fichiers = execFileSync('git', ['ls-files', '-co', '--exclude-standard', 'apps/*/*/ci/cadence.json'], { cwd: racine, encoding: 'utf8' }).trim().split('\n')
  for (const f of fichiers) {
    const { jours } = JSON.parse(await readFile(join(racine, f), 'utf8'))
    assert.ok(Number.isInteger(jours) && jours > 0 && jours < 90, f)
    assert.ok(existsSync(join(racine, dirname(f), 'construire.sh')), f)
  }
})
