import { readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { policy } from '../../../../scripts/estompe/update-policy.mjs'

const dossier = process.argv[2]
const chemin = join(dossier, 'latest.json')
const latest = JSON.parse(readFileSync(chemin, 'utf8'))
const archives = readdirSync(dossier).filter((f) => /^Plbls_.+\.app\.tar\.gz$/.test(f))
if (archives.length !== 1) throw new Error(`une seule app Mac attendue dans ${dossier} : ${archives.join(', ') || 'aucune'}`)
const [archive] = archives
const version = archive.slice('Plbls_'.length, -'.app.tar.gz'.length)
const signature = readFileSync(join(dossier, `${archive}.sig`), 'utf8').trim()
const mac = { signature, url: new URL(archive, latest.platforms['windows-x86_64'].url).href }
const platforms = { 'darwin-aarch64': mac, 'darwin-x86_64': mac }
writeFileSync(join(dossier, 'mac.json'), JSON.stringify({ ...latest, version, ...policy('macos'), platforms }, null, 2))
if (version === latest.version) writeFileSync(chemin, JSON.stringify({ ...latest, platforms: { ...latest.platforms, ...platforms } }, null, 2))
console.log(`mac.json : ${archive}`)
