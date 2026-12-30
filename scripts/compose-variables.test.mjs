import { test } from 'node:test'
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { basename } from 'node:path'
import { COMPOSES, lireVariables } from './check-variables.mjs'

const racine = new URL('..', import.meta.url)
const lire = (chemin) => readFileSync(new URL(chemin, racine), 'utf8')
const fichiers = execFileSync('git', ['ls-files', '--cached', '--others', '--exclude-standard', ...COMPOSES], { cwd: racine, encoding: 'utf8' }).trim().split('\n')
const exemples = execFileSync('git', ['ls-files', '--cached', '--others', '--exclude-standard', 'deploy/.env.example', 'deploy/*/.env.example'], { cwd: racine, encoding: 'utf8' }).trim().split('\n')
const cles = (chemin) => [...lire(chemin).matchAll(/^(?:# )?([A-Z][A-Z0-9_]+)=/gm)].map((m) => m[1])
const nom = (f) => basename(f, '.yml')
const appli = (f) => f.startsWith('deploy/applis/')
const GROUPES = { qbittorrent: ['gluetun', 'qbittorrent', 'cross-seed'] }
const INTERPOLES = ['livekit', 'valhalla', 'photon']
const SANS_VARIABLE = ['transcribe']
const variables = lireVariables(lire('variables.toml'))

test('un fichier par service, les applis sur le réseau commun, aucune image flottante hors de celles de Plbls', () => {
  for (const f of fichiers) {
    const bloc = lire(f).split(/^(?=[a-z])/m).find((b) => b.startsWith('services:'))
    assert.deepEqual([...bloc.matchAll(/^ {2}([a-z-]+):$/gm)].map((m) => m[1]), GROUPES[nom(f)] ?? [nom(f)], f)
    if (appli(f)) assert.match(bloc, /networks: \[plbls-net\b/, f)
    assert.equal(bloc.match(/^ {4}security_opt: \[no-new-privileges:true\]$/gm)?.length, (GROUPES[nom(f)] ?? [f]).length, f)
    for (const [, image] of bloc.matchAll(/^ {4}image: (.+)$/gm)) assert.match(image, /^ghcr\.io\/plblsfr\/|@sha256:[0-9a-f]{64}$/, f)
  }
})

test('les variables viennent de env_file: .env, jamais recopiées une à une', () => {
  for (const f of fichiers.filter(appli)) {
    const texte = lire(f)
    assert.equal(/^ {4}env_file: \.env$/m.test(texte), ![...INTERPOLES, ...SANS_VARIABLE].includes(nom(f)), f)
    assert.doesNotMatch(texte, /^ {6}- [A-Z][A-Z0-9_]+$|^ {6}([A-Z][A-Z0-9_]+): \$\{\1\b/m, f)
  }
})

test('chaque variable des .env.example est attribuée à un service', () => {
  assert.deepEqual(exemples.flatMap(cles).filter((c) => !variables.get(c)?.services.length), [])
})

test('un jeton aegis n\'est attribué qu\'à aegis et son client', () => {
  const jetons = [...variables].filter(([c]) => c.startsWith('AEGIS_TOKEN_'))
  assert.ok(jetons.length > 0)
  for (const [j, { services }] of jetons) assert.ok(services.includes('aegis') && services.length <= 2, `${j} : ${services}`)
})

test('volumes et réseaux s’écrivent sous une forme que Coolify accepte', () => {
  for (const f of fichiers) {
    const texte = lire(f)
    assert.doesNotMatch(texte, /^ +target: .*\$\{|^ +- [^\n]*:\/[\w\/.-]*\$\{/m, `${f} : variable dans un chemin de conteneur`)
    assert.doesNotMatch(texte, /^ +(source|name): .*\$\{\w+:?\?|^ +- \$\{\w+[^}]*\}[^\n:]*:\//m, `${f} : volume ou réseau refusé par Coolify`)
  }
})
