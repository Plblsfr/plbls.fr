import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const dossier = process.argv[2]
const chemin = join(dossier, 'latest.json')
const latest = JSON.parse(readFileSync(chemin, 'utf8'))
const archive = `Plbls_${latest.version}.app.tar.gz`
const signature = readFileSync(join(dossier, `${archive}.sig`), 'utf8').trim()
const mac = { signature, url: new URL(archive, latest.platforms['windows-x86_64'].url).href }
latest.platforms['darwin-aarch64'] = mac
latest.platforms['darwin-x86_64'] = mac
writeFileSync(chemin, JSON.stringify(latest, null, 2))
console.log(`latest.json : ${archive}`)
