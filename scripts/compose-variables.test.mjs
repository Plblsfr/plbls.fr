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
const services = Object.fromEntries(fichiers.map((f) => [f.match(/docker-compose\.(.+)\.yml$/)[1], [...lire(f).matchAll(/^ {6}- ([A-Z][A-Z0-9_]+)$/gm)].map((m) => m[1])]))

test('un fichier par service, rejoignant le réseau commun', () => {
  for (const f of fichiers) {
    const bloc = lire(f).split(/^(?=[a-z])/m).find((b) => b.startsWith('services:'))
    assert.deepEqual([...bloc.matchAll(/^ {2}([a-z-]+):$/gm)].map((m) => m[1]), [f.match(/docker-compose\.(.+)\.yml$/)[1]], f)
    assert.match(bloc, /networks: \[plbls-net\b/, f)
    assert.match(bloc, /security_opt: \[no-new-privileges:true\]/, f)
  }
})

test('aucun service ne charge toutes les variables de la stack', () => {
  assert.doesNotMatch(compose, /env_file/)
})

test('chaque variable des .env.example est transmise à un service', () => {
  const transmises = new Set([...Object.values(services).flat(), ...[...compose.matchAll(/\$\{([A-Z][A-Z0-9_]+)/g)].map((m) => m[1])])
  assert.deepEqual(exemples.flatMap(cles).filter((c) => !transmises.has(c)), [])
})

test('un jeton aegis ne va qu\'à aegis et à son client', () => {
  const jetons = [...new Set(Object.values(services).flat().filter((c) => c.startsWith('AEGIS_TOKEN_')))]
  assert.ok(jetons.length > 0)
  for (const j of jetons) {
    const lecteurs = Object.keys(services).filter((s) => services[s].includes(j))
    assert.ok(lecteurs.includes('aegis') && lecteurs.length <= 2, `${j} : ${lecteurs}`)
  }
})
