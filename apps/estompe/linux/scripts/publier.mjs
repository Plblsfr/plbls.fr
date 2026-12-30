import { execFileSync } from 'node:child_process'
import { cpSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { policy } from '../../../../scripts/estompe/update-policy.mjs'

const racine = join(import.meta.dirname, '../../../..')
const appimage = join(import.meta.dirname, '../dist/Plbls.AppImage')
const sortie = process.argv[2]
const { version } = JSON.parse(readFileSync(join(racine, 'apps/estompe/windows/src-tauri/tauri.conf.json'), 'utf8'))

execFileSync(join(racine, 'node_modules/.bin/tauri'), ['signer', 'sign', appimage], { stdio: 'inherit', env: { TAURI_SIGNING_PRIVATE_KEY_PASSWORD: '', ...process.env } })
mkdirSync(join(sortie, 'release'), { recursive: true })
cpSync(appimage, join(sortie, 'release/Plbls.AppImage'))
writeFileSync(join(sortie, 'linux.json'), JSON.stringify({ version, notes: '', signature: readFileSync(`${appimage}.sig`, 'utf8').trim(), ...policy('linux') }))
