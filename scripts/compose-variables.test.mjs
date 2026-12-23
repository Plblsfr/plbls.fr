import { test } from 'node:test'
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'

const racine = new URL('..', import.meta.url)
const lire = (chemin) => readFileSync(new URL(chemin, racine), 'utf8')
const compose = lire('deploy/docker-compose.yml')
const exemples = execFileSync('git', ['ls-files', 'deploy/.env.example', 'deploy/*/.env.example'], { cwd: racine, encoding: 'utf8' }).trim().split('\n')
const cles = (chemin) => [...lire(chemin).matchAll(/^(?:# )?([A-Z][A-Z0-9_]+)=/gm)].map((m) => m[1])
const services = Object.fromEntries(compose.slice(compose.indexOf('\nservices:'), compose.indexOf('\nconfigs:')).split(/\n {2}(?=[a-z][a-z-]*:\n)/).slice(1)
  .map((bloc) => [bloc.slice(0, bloc.indexOf(':')), [...bloc.matchAll(/^ {6}- ([A-Z][A-Z0-9_]+)$/gm)].map((m) => m[1])]))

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
