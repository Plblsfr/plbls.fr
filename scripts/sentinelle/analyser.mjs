import { execFile, execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { connect } from 'node:tls'
import { fileURLToPath } from 'node:url'
import { promisify } from 'node:util'

const executer = promisify(execFile)
const racine = fileURLToPath(new URL('../..', import.meta.url))
const TRIVY = 'ghcr.io/aquasecurity/trivy:0.77.0@sha256:6c905f47039ccead7e05e9c452b9a880e02d5a410d7eb6b70fa71fd9f7f54a36'
const NOTRES = 'ghcr.io/plblsfr/'
const JOUR = 86_400_000
const PRIVEES = [
  'https://auth.plbls.fr/admin/master/console/',
  'https://auth.plbls.fr/metrics',
  'https://auth.plbls.fr/health',
  'https://api.plbls.fr/aegis/healthz',
  'https://api.plbls.fr/valhalla/status',
  'https://api.plbls.fr/photon/api?q=paris',
  'https://plbls.fr/.env',
  'https://plbls.fr/.git/HEAD',
]
const DOMAINES = ['plbls.fr', 'api.plbls.fr', 'auth.plbls.fr', 'status.plbls.fr', 'voice.plbls.fr', 'turn.plbls.fr']

export const images = (compose) => [...new Set([...compose.matchAll(/^ {4}image: (\S+)$/gm)].map((m) => m[1].replace(/\$\{\w+:-(\w+)\}/, '$1')))]
export const composes = () => execFileSync('git', ['ls-files', 'deploy/*/docker-compose.*.yml'], { cwd: racine, encoding: 'utf8' }).trim().split('\n')
  .map((f) => readFileSync(`${racine}/${f}`, 'utf8')).join('\n')
export const nomImage = (image) => `Image ${image.replace(/@.*/, '').replace(NOTRES, '')}`

export const failles = (resultats) => resultats.flatMap((r) => r.Vulnerabilities ?? []).map((v) => ({
  id: v.VulnerabilityID, package: v.PkgName, version: v.InstalledVersion ?? '', fixed: v.FixedVersion ?? '', severity: v.Severity, title: v.Title ?? '',
}))

export async function pagesOuvertes(urls, lire = fetch) {
  const vues = await Promise.all(urls.map(async (url) => {
    const r = await lire(url, { redirect: 'manual', signal: AbortSignal.timeout(15_000) }).catch(() => null)
    const accueil = new URL(url).host === 'plbls.fr' && r?.headers.get('content-type')?.startsWith('text/html')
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
  s.on('error', non).on('timeout', () => s.destroy(new Error('délai dépassé')))
})

async function trivy(genre, cible, acces = []) {
  const { stdout } = await executer('docker', ['run', '--rm', '-v', 'trivy-cache:/root/.cache', '-v', `${racine}:/depot:ro`, ...acces, TRIVY,
    genre, '--quiet', '--format', 'json', '--scanners', 'vuln', '--severity', 'HIGH,CRITICAL', '--timeout', '20m', ...(genre === 'image' ? ['--image-src', 'remote'] : []), cible], { maxBuffer: 1 << 28 })
  return JSON.parse(stdout).Results ?? []
}

async function principal() {
  const base = readFileSync(`${racine}/plbls.env`, 'utf8').match(/^SENTINELLE_PUBLIC_URL=(.+)$/m)[1]
  const jeton = process.env.SENTINELLE_ANALYSE_TOKEN
  if (!jeton) throw new Error('SENTINELLE_ANALYSE_TOKEN manquant')
  let rates = 0
  const faire = async (nom, lire) => {
    try {
      const parElement = await lire()
      for (const [element, flaws] of Object.entries(parElement)) {
        const r = await fetch(`${base}/analyses`, {
          method: 'POST', redirect: 'error', signal: AbortSignal.timeout(30_000),
          headers: { authorization: `Bearer ${jeton}`, 'content-type': 'application/json' }, body: JSON.stringify({ element, flaws }),
        })
        if (!r.ok) throw new Error(`Sentinelle répond ${r.status}`)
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
