import { execFile, execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { connect } from 'node:tls'
import { fileURLToPath } from 'node:url'
import { promisify } from 'node:util'
import { COMPOSES } from '../check-variables.mjs'
import { lireEnv } from '../estompe/tauri-adresses.mjs'

const executer = promisify(execFile)
const racine = fileURLToPath(new URL('../..', import.meta.url))
const TRIVY = 'ghcr.io/aquasecurity/trivy:0.77.0@sha256:6c905f47039ccead7e05e9c452b9a880e02d5a410d7eb6b70fa71fd9f7f54a36'
const NOTRES = 'ghcr.io/plblsfr/'
const JOUR = 86_400_000
const env = lireEnv()
const web = new URL(env.WEB_PUBLIC_URL)
const [auth, api] = [env.KEYCLOAK_ISSUER, env.API_URL].map((u) => new URL(u).origin)
const PRIVEES = [
  `${auth}/admin/master/console/`,
  `${auth}/metrics`,
  `${auth}/health`,
  `${api}/aegis/healthz`,
  `${api}/valhalla/status`,
  `${api}/photon/api?q=paris`,
  `${web.origin}/.env`,
  `${web.origin}/.git/HEAD`,
]
export const domaines = (e) => [...new Set(Object.entries(e).filter(([k, v]) => k !== 'TANIERE_URL' && /^(https|wss):\/\/[^,]+$/.test(v)).map(([, v]) => new URL(v).host).filter((h) => h === e.DOMAINE || h.endsWith(`.${e.DOMAINE}`)))]
const DOMAINES = [...domaines(env), lireEnv(readFileSync(`${racine}/deploy/applis/.env.example`, 'utf8')).LIVEKIT_TURN_DOMAIN]

export const images = (compose) => [...new Set([...compose.matchAll(/^ {4}image: (\S+)$/gm)].map((m) => m[1].replace(/\$\{\w+:-(\w+)\}/, '$1')))]
export const composes = () => execFileSync('git', ['ls-files', ...COMPOSES], { cwd: racine, encoding: 'utf8' }).trim().split('\n')
  .map((f) => readFileSync(`${racine}/${f}`, 'utf8')).join('\n')
export const nomImage = (image) => `Image ${image.replace(/@.*/, '').replace(NOTRES, '')}`

export const failles = (resultats) => resultats.flatMap((r) => r.Vulnerabilities ?? []).map((v) => ({
  id: v.VulnerabilityID, package: v.PkgName, version: v.InstalledVersion ?? '', fixed: v.FixedVersion ?? '', severity: v.Severity, title: v.Title ?? '',
}))

export async function pagesOuvertes(urls, lire = fetch) {
  const vues = await Promise.all(urls.map(async (url) => {
    const r = await lire(url, { redirect: 'manual', signal: AbortSignal.timeout(15_000) }).catch(() => null)
    const accueil = new URL(url).host === web.host && r?.headers.get('content-type')?.startsWith('text/html')
    return r?.ok && !accueil ? [{ id: 'page-ouverte', package: url, version: '', fixed: 'à fermer', severity: 'CRITICAL', title: 'Page interne joignable depuis Internet' }] : []
  }))
  return vues.flat()
}

export function certificat(domaine, expire, maintenant = Date.now()) {
  const jours = Math.floor((expire - maintenant) / JOUR)
  if (jours >= 14) return []
  return [{ id: 'certificat', package: domaine, version: '', fixed: 'à renouveler', severity: jours < 7 ? 'CRITICAL' : 'HIGH', title: `Certificat valable jusqu’au ${new Date(expire).toISOString().slice(0, 10)}` }]
}

const expiration = (domaine) => new Promise((ok, non) => {
  const s = connect({ host: domaine, port: 443, servername: domaine, rejectUnauthorized: false, timeout: 15_000 }, () => { ok(Date.parse(s.getPeerCertificate().valid_to)); s.end() })
  s.on('error', (e) => non(new Error(`${domaine} : ${e.message}`))).on('timeout', () => s.destroy(new Error('délai dépassé')))
})

export const refus = async (r) => (r.headers.get('content-type') ?? '').startsWith('application/json')
  ? `Sentinelle répond ${r.status} : ${(await r.json()).message}`
  : `${r.status} avant d’atteindre Sentinelle, par ${r.headers.get('server') ?? 'un intermédiaire'} (cf-ray ${r.headers.get('cf-ray') ?? 'absent'})`

async function trivy(genre, cible, acces = []) {
  const { stdout } = await executer('docker', ['run', '--rm', '-v', 'trivy-cache:/root/.cache', '-v', `${racine}:/depot:ro`, ...acces, TRIVY,
    genre, '--quiet', '--format', 'json', '--scanners', 'vuln', '--severity', 'HIGH,CRITICAL', '--timeout', '20m', ...(genre === 'image' ? ['--image-src', 'remote'] : []), cible], { maxBuffer: 1 << 28 })
  return JSON.parse(stdout).Results ?? []
}

async function principal() {
  const base = env.SENTINELLE_PUBLIC_URL
  const jeton = process.env.SENTINELLE_ANALYSE_TOKEN
  const absents = Object.entries({ SENTINELLE_ANALYSE_TOKEN: jeton, SENTINELLE_PACKAGES_TOKEN: process.env.TRIVY_PASSWORD }).filter(([, v]) => !v).map(([k]) => k)
  if (absents.length) throw new Error(`Secret absent de l’environnement GitHub packages : ${absents.join(', ')}`)
  let rates = 0
  const faire = async (nom, lire) => {
    try {
      const parElement = await lire()
      for (const [element, flaws] of Object.entries(parElement)) {
        const r = await fetch(`${base}/analyses`, {
          method: 'POST', redirect: 'error', signal: AbortSignal.timeout(30_000),
          headers: { authorization: `Bearer ${jeton}`, 'content-type': 'application/json' }, body: JSON.stringify({ element, flaws }),
        })
        if (!r.ok) throw new Error(await refus(r))
      }
      console.log(`${nom} : analysé`)
    } catch (e) {
      rates++
      console.error(`::error::${nom} : ${String(e.stderr || e.message).trim().split('\n').at(-1)}`)
    }
  }

  await faire('Dépendances', async () => {
    const verrous = execFileSync('git', ['ls-files', '*Cargo.lock', '*package-lock.json'], { cwd: racine, encoding: 'utf8' }).trim().split('\n')
    const resultats = await trivy('fs', '/depot')
    return Object.fromEntries(verrous.map((v) => [v, failles(resultats.filter((r) => r.Target === v))]))
  })
  for (const image of images(composes())) {
    const acces = image.startsWith(NOTRES) ? ['-e', 'TRIVY_USERNAME', '-e', 'TRIVY_PASSWORD'] : []
    await faire(nomImage(image), async () => ({ [nomImage(image)]: failles(await trivy('image', image, acces)) }))
  }
  await faire('Vu d’Internet', async () => {
    const dates = await Promise.all(DOMAINES.map(async (d) => certificat(d, await expiration(d))))
    return { 'Vu d’Internet': [...await pagesOuvertes(PRIVEES), ...dates.flat()] }
  })
  process.exitCode = rates ? 1 : 0
}

if (process.argv[1] === fileURLToPath(import.meta.url)) await principal()
