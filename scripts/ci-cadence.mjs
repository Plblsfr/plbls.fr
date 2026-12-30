import { execFileSync } from 'node:child_process'
import { readFileSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { candidatNatif, versionApp } from './ci-plan.mjs'
import { decroissant } from './ci-retention.mjs'
import { policy } from './estompe/update-policy.mjs'

const git = (...args) => execFileSync('git', args, { encoding: 'utf8' }).trim()

export function aConstruire(livree, jours, { mandatory, minVersion }, aujourdhui) {
  if (!livree || mandatory || (minVersion && decroissant(livree.version, minVersion) > 0)) return true
  return Date.parse(aujourdhui) - Date.parse(livree.date) >= jours * 86400e3
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const aujourdhui = new Date().toISOString().slice(0, 10)
  for (const fichier of git('ls-files', 'apps/*/*/ci/cadence.json').split('\n').filter(Boolean)) {
    const [, projet, plateforme] = fichier.split('/')
    const cadence = JSON.parse(readFileSync(fichier, 'utf8'))
    const surMain = git('ls-tree', '--name-only', 'origin/main', fichier) !== ''
    const publiee = (surMain ? JSON.parse(git('show', `origin/main:${fichier}`)) : cadence).livree
    const version = versionApp(projet)
    const nouvelle = version !== versionApp(projet, 'origin/main') && aConstruire(publiee, cadence.jours, policy(plateforme), aujourdhui)
    const livree = nouvelle ? { version, date: aujourdhui, candidat: candidatNatif('construire', projet, plateforme) } : publiee
    writeFileSync(fichier, `${JSON.stringify({ ...cadence, livree }, null, 2)}\n`)
    console.log(`${projet} ${plateforme} : ${nouvelle ? `construite en ${version}` : `reste en ${livree?.version}`}`)
  }
}
