import { test } from 'node:test'
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { dirname } from 'node:path'

const racine = new URL('..', import.meta.url)

test('Dependabot suit chaque Dockerfile du dépôt', () => {
  const config = readFileSync(new URL('.github/dependabot.yml', racine), 'utf8')
  const suivis = config.match(/package-ecosystem: docker\n\s+directories: \[(.+)\]/)[1].split(', ')
  const dossiers = execFileSync('git', ['ls-files', '*Dockerfile'], { cwd: racine, encoding: 'utf8' }).trim().split('\n').map((f) => `/${dirname(f)}`)
  assert.deepEqual([...suivis].sort(), [...new Set(dossiers)].sort())
})
