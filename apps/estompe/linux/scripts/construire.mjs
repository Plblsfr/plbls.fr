import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { appendFileSync, chmodSync, cpSync, existsSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { adresses, lireEnv } from '../../../../scripts/estompe/tauri-adresses.mjs'

const racine = join(import.meta.dirname, '../../../..')
const linux = join(import.meta.dirname, '..')
const tauri = join(racine, 'apps/estompe/windows/src-tauri')
const dossier = join(linux, 'dist/AppDir')
const application = join(dossier, 'resources/app')
const sortie = join(linux, 'dist/Plbls.AppImage')
const paquet = (nom) => join(racine, 'node_modules', nom)
const lancer = (commande, args, options) => execFileSync(commande, args, { stdio: 'inherit', cwd: racine, ...options })

const conf = JSON.parse(readFileSync(join(tauri, 'tauri.conf.json'), 'utf8'))
const env = lireEnv()

rmSync(join(linux, 'dist'), { recursive: true, force: true })
const electron = paquet('electron')
if (!existsSync(join(electron, 'dist/electron'))) lancer('node', [join(electron, 'install.js')])
cpSync(join(electron, 'dist'), dossier, { recursive: true, verbatimSymlinks: true })
renameSync(join(dossier, 'electron'), join(dossier, 'plbls'))
for (const inutile of ['chrome-sandbox', 'resources/default_app.asar']) rmSync(join(dossier, inutile), { force: true })

lancer('npm', ['run', 'build', '--workspace', 'web/plbls', '--', '--mode', 'linux', '--outDir', join(application, 'web'), '--emptyOutDir'])
for (const f of ['main.mjs', 'coeur.mjs', 'preload.cjs', 'plbls.desktop']) cpSync(join(linux, 'electron', f), join(application, f))
cpSync(paquet('@noble/hashes'), join(application, 'node_modules/@noble/hashes'), { recursive: true })
cpSync(join(tauri, 'icons/128x128@2x.png'), join(application, 'icone.png'))
writeFileSync(join(application, 'package.json'), JSON.stringify({ name: 'plbls', productName: 'Plbls', version: conf.version, main: 'main.mjs', desktopName: 'plbls.desktop' }))
writeFileSync(join(application, 'reglages.json'), JSON.stringify({
  csp: adresses(env).csp, clePublique: conf.plugins.updater.pubkey, keycloak: env.KEYCLOAK_ISSUER, gateway: env.GATEWAY_URL, web: env.WEB_PUBLIC_URL,
  misesAJour: `${env.WEB_PUBLIC_URL.replace(/\/$/, '')}/updates`,
}))

for (const f of ['AppRun', 'plbls.desktop']) cpSync(join(linux, 'electron', f), join(dossier, f))
const cible = join(racine, 'target/partage-linux')
lancer('cargo', ['+stable', 'build', '--release', '--locked', '--manifest-path', join(linux, 'partage/Cargo.toml'), '--target-dir', cible])
cpSync(join(cible, 'release/plbls-partage'), join(dossier, 'plbls-partage'))
writeFileSync(join(dossier, 'construction'), `${conf.version} ${new Date().toISOString()}\n`)
cpSync(join(application, 'icone.png'), join(dossier, 'plbls.png'))
cpSync(join(application, 'icone.png'), join(dossier, '.DirIcon'))

const runtime = JSON.parse(readFileSync(join(import.meta.dirname, 'runtime.json'), 'utf8'))
const amorce = Buffer.from(await (await fetch(runtime.adresse)).arrayBuffer())
if (createHash('sha256').update(amorce).digest('hex') !== runtime.sha256) throw new Error('empreinte du démarreur AppImage inattendue')
const contenu = join(linux, 'dist/contenu.squashfs')
lancer('mksquashfs', [dossier, contenu, '-root-owned', '-no-progress', '-quiet', '-comp', 'zstd'])
writeFileSync(sortie, amorce)
appendFileSync(sortie, readFileSync(contenu))
rmSync(contenu)
chmodSync(sortie, 0o755)
console.log(`Prêt : ${sortie}`)
