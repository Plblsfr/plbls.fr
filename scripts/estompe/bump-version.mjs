// Sans argument (CI, sur develop, quand une PR vers main est ouverte) : écrit dans .version les versions de main montées d'après les fusions pas encore livrées,
// une seule montée par élément (minor s'il y a une feat/, sinon patch), et les recopie dans les manifestes des services. Relancé, donne le même résultat.
// Fusions pas encore livrées : celles de develop qui suivent, sur la première lignée de main, le dernier commit qui a modifié .version.
// Une version majeure écrite à la main sur develop est gardée ; un élément retiré de .version sur develop le reste.
// Avec --manifestes : écrit la version de chaque service de .version (un service Rust absent de .version garde son manifeste) dans api/<service>/Cargo.toml, Cargo.lock, packages/ui/package.json et package-lock.json.
// Avec --apply (build des apps) : écrit les versions de .version dans les tauri.conf.json, Cargo.toml et Cargo.lock de apps/estompe/{windows,android}.
// Les chemins sont relatifs à la racine du dépôt.
import { execFileSync } from 'node:child_process'
import { readFileSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { pendingVersions, SERVICES_RUST } from './version.mjs'

const git = (...args) => execFileSync('git', args, { encoding: 'utf8' }).trim()
process.chdir(fileURLToPath(new URL('../..', import.meta.url)))
const lire = (p) => readFileSync(p, 'utf8')
const lireJson = (p) => JSON.parse(lire(p))
const ecrireJson = (p, v) => writeFileSync(p, JSON.stringify(v, null, 2) + '\n')
const remplacer = (p, re, v) => writeFileSync(p, lire(p).replace(re, (_, pre) => `${pre}"${v}"`))
const echapper = (s) => s.replace(/[.*+?^${}()|[\]\\-]/g, '\\$&')

const UI = 'packages/ui'
const cargo = (s) => `api/${s}/Cargo.toml`
const paquet = (s) => lire(cargo(s)).match(/^name = "(.*)"/m)[1]

function ecrireManifestes(versions) {
  for (const s of SERVICES_RUST.filter((s) => versions[s])) {
    remplacer(cargo(s), /^(version = )".*"/m, versions[s])
    remplacer('Cargo.lock', new RegExp(`(\\nname = "${echapper(paquet(s))}"\\nversion = )".*"`), versions[s])
  }
  ecrireJson(`${UI}/package.json`, { ...lireJson(`${UI}/package.json`), version: versions.ui })
  const verrou = lireJson('package-lock.json')
  verrou.packages[UI].version = versions.ui
  ecrireJson('package-lock.json', verrou)
}

const versions = lireJson('.version')

if (process.argv.includes('--manifestes')) {
  ecrireManifestes(versions)
} else if (process.argv.includes('--apply')) {
  const v = versions.app
  for (const app of ['windows', 'android']) {
    const path = `apps/estompe/${app}/src-tauri/tauri.conf.json`
    ecrireJson(path, { ...lireJson(path), version: v })
    for (const [file, re] of [['Cargo.toml', /^(version = )".*"/m], ['Cargo.lock', /(name = "estompe"\nversion = )".*"/]]) {
      remplacer(`apps/estompe/${app}/src-tauri/${file}`, re, v)
    }
    console.log(`${app} ${v}`)
  }
} else {
  const depuis = git('log', '-1', '--first-parent', '--format=%H', 'origin/main', '--', '.version')
  const commits = git('rev-list', '--first-parent', '--merges', '--reverse', `${depuis}..HEAD`).split('\n').filter(Boolean)
  const publiees = JSON.parse(git('show', 'origin/main:.version'))
  const next = pendingVersions(publiees, commits.map((c) => ({
    subject: git('log', '-1', '--format=%s', c),
    files: git('diff', '--name-only', `${c}^1`, c).split('\n').filter(Boolean),
  })))
  for (const e of Object.keys(publiees)) if (!(e in versions)) delete next[e]
  const majeure = (v) => Number((v ?? '0').split('.')[0])
  for (const [e, v] of Object.entries(versions)) if (majeure(v) > majeure(next[e])) next[e] = v
  ecrireJson('.version', next)
  ecrireManifestes(next)
  console.log(JSON.stringify(next))
}
