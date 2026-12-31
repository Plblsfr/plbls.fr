// Adresses des apps Windows et Android déduites de plbls.env : CSP des deux tauri.conf.json et adresse du module de mise à jour de Windows.
// Sans argument : vérifie que les tauri.conf.json sont à jour (code 1 sinon). Avec --apply : les réécrit.
import { readFileSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const racine = (p) => fileURLToPath(new URL(`../../${p}`, import.meta.url))
export const CONFS = ['apps/estompe/windows/src-tauri/tauri.conf.json', 'apps/estompe/android/src-tauri/tauri.conf.json']

export const lireEnv = (texte = readFileSync(racine('plbls.env'), 'utf8')) =>
  Object.fromEntries(texte.split('\n').map((l) => /^([A-Z0-9_]+)=(.*)$/.exec(l.trim())).filter(Boolean).map((m) => [m[1], m[2]]))

const origine = (u) => (u ? new URL(u).origin : '')
const ws = (u) => u.replace(/^http/, 'ws')
const http = (u) => u.replace(/^ws/, 'http')
const uniques = (l) => [...new Set(l.filter(Boolean))].join(' ')

export function adresses(env) {
  const api = origine(env.API_URL)
  const voix = origine(env.VOICE_URL)
  const services = ['ENTRACTE', 'SABLIER', 'TIRELIRE', 'PELLICULE', 'ESCALE', 'TANIERE'].map((s) => origine(env[`${s}_PUBLIC_URL`]))
  const web = origine(env.WEB_PUBLIC_URL)
  const medias = uniques([api, origine(env.ENTRACTE_PUBLIC_URL)])
  const requetes = uniques([api, ws(api), origine(env.GATEWAY_URL), http(voix), voix, ...services, web])
  const csp = `default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: asset: http://asset.localhost https://*.${new URL(web).host} https://*.giphy.com https://img.youtube.com ${origine(env.GEOPF_URL)}; font-src 'self'; media-src 'self' blob: asset: http://asset.localhost ${medias}; connect-src 'self' ipc: http://ipc.localhost asset: http://asset.localhost ${requetes} ${origine(env.GEOPF_URL)}; object-src 'none'; base-uri 'none'; frame-src ${web} https://www.youtube-nocookie.com https://player.twitch.tv https://clips.twitch.tv https://player.vimeo.com https://www.dailymotion.com`
  return { csp, misesAJour: `${env.WEB_PUBLIC_URL.replace(/\/$/, '')}/updates/latest.json` }
}

export const adressesDe = (fichier, env) => {
  if (!fichier.includes('/android/')) return adresses(env)
  const a = adresses({ ...env, ENTRACTE_PUBLIC_URL: '' })
  return { ...a, csp: a.csp.replace(/(connect-src|media-src) 'self'/g, "$1 'self' https:") }
}

export function appliquer(conf, a) {
  const c = structuredClone(conf)
  c.app.security.csp = a.csp
  if (c.plugins?.updater) c.plugins.updater.endpoints = [a.misesAJour]
  return c
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const env = lireEnv()
  let ecart = false
  for (const f of CONFS) {
    const avant = readFileSync(racine(f), 'utf8')
    const apres = `${JSON.stringify(appliquer(JSON.parse(avant), adressesDe(f, env)), null, 2)}\n`
    if (avant === apres) continue
    if (process.argv.includes('--apply')) writeFileSync(racine(f), apres)
    else { console.error(`${f} n'est pas à jour : node scripts/estompe/tauri-adresses.mjs --apply`); ecart = true }
  }
  process.exit(ecart ? 1 : 0)
}
