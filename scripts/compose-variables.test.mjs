import { test } from 'node:test'
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'

const racine = new URL('..', import.meta.url)
const lire = (chemin) => readFileSync(new URL(chemin, racine), 'utf8')
const fichiers = execFileSync('git', ['ls-files', 'deploy/*/docker-compose.*.yml'], { cwd: racine, encoding: 'utf8' }).trim().split('\n')
const compose = fichiers.map(lire).join('\n')
const exemples = execFileSync('git', ['ls-files', 'deploy/.env.example', 'deploy/*/.env.example'], { cwd: racine, encoding: 'utf8' }).trim().split('\n')
const cles = (chemin) => [...lire(chemin).matchAll(/^(?:# )?([A-Z][A-Z0-9_]+)=/gm)].map((m) => m[1])
const nom = (f) => f.match(/docker-compose\.(.+)\.yml$/)[1]
const INTERPOLES = ['redis', 'livekit', 'valhalla', 'photon']
const SANS_VARIABLE = ['transcribe', 'cdn']
const documentees = Object.fromEntries([...lire('deploy/README.md').matchAll(/^\| `([a-z-]+)` \| ((?:`[A-Z][A-Z0-9_]+`(?:, )?)+) \|$/gm)].map((m) => [m[1], [...m[2].matchAll(/`(\w+)`/g)].map((v) => v[1])]))

test('un fichier par service, rejoignant le réseau commun', () => {
  for (const f of fichiers) {
    const bloc = lire(f).split(/^(?=[a-z])/m).find((b) => b.startsWith('services:'))
    assert.deepEqual([...bloc.matchAll(/^ {2}([a-z-]+):$/gm)].map((m) => m[1]), [nom(f)], f)
    assert.match(bloc, /networks: \[plbls-net\b/, f)
    assert.match(bloc, /security_opt: \[no-new-privileges:true\]/, f)
  }
})

test('les variables viennent de env_file: .env, jamais recopiées une à une', () => {
  for (const f of fichiers) {
    const texte = lire(f)
    assert.equal(/^ {4}env_file: \.env$/m.test(texte), ![...INTERPOLES, ...SANS_VARIABLE].includes(nom(f)), f)
    assert.doesNotMatch(texte, /^ {6}- [A-Z][A-Z0-9_]+$|^ {6}([A-Z][A-Z0-9_]+): \$\{\1\b/m, f)
  }
})

test('chaque variable des .env.example est documentée pour un service ou lue par un compose', () => {
  const connues = new Set([...Object.values(documentees).flat(), ...[...compose.matchAll(/\$\{([A-Z][A-Z0-9_]+)/g)].map((m) => m[1])])
  assert.deepEqual(exemples.flatMap(cles).filter((c) => !connues.has(c)), [])
})

test('un jeton aegis n\'est documenté que pour aegis et son client', () => {
  const jetons = [...new Set(Object.values(documentees).flat().filter((c) => c.startsWith('AEGIS_TOKEN_')))]
  assert.ok(jetons.length > 0)
  for (const j of jetons) {
    const lecteurs = Object.keys(documentees).filter((s) => documentees[s].includes(j))
    assert.ok(lecteurs.includes('aegis') && lecteurs.length <= 2, `${j} : ${lecteurs}`)
  }
})
