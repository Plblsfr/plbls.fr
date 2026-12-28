import { execFileSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import { COMPOSANTS, IMAGES } from './ci-plan.mjs'

const GARDEES = 3
const CANDIDAT_JOURS = 30
const FIXES = ['latest', 'edge', 'beta', 'buildcache']

const nombres = (version) => version.match(/\d+/g).map(Number)
export function decroissant(a, b) {
  const [x, y] = [nombres(a), nombres(b)]
  for (let i = 0; i < Math.max(x.length, y.length); i++) if ((x[i] ?? 0) !== (y[i] ?? 0)) return (y[i] ?? 0) - (x[i] ?? 0)
  return 0
}

export function versionsParComposant(tags) {
  const versions = {}
  for (const tag of tags) {
    const [, composant, version] = tag.match(/^(.+)-v(\d+\.\d+\.\d+)$/) ?? []
    if (composant) (versions[composant] ??= []).push(version)
  }
  for (const liste of Object.values(versions)) liste.sort(decroissant)
  return versions
}

export function perimes(tags, releases) {
  const livraisons = releases.filter((r) => !r.draft && r.tag_name.startsWith('livraison-')).sort((a, b) => b.published_at.localeCompare(a.published_at))
  const gardees = livraisons.slice(0, GARDEES).map((r) => r.tag_name)
  return {
    releases: livraisons.slice(GARDEES),
    tags: [
      ...tags.filter((t) => t.startsWith('livraison-') && !gardees.includes(t)),
      ...Object.entries(versionsParComposant(tags)).flatMap(([c, versions]) => versions.slice(COMPOSANTS[c] ? GARDEES : 0).map((v) => `${c}-v${v}`)),
    ],
  }
}

export function trierImages(entrees, maintenant = Date.now()) {
  const etiquetees = entrees.map((e) => ({ id: e.id, creee: Date.parse(e.created_at), tags: e.metadata.container.tags })).filter((e) => e.tags.length)
  const version = (e) => e.tags.filter((t) => /^\d+\.\d+/.test(t)).sort(decroissant)[0]
  const livrees = etiquetees.filter(version).sort((a, b) => decroissant(version(a), version(b)))
  const gardees = new Set(livrees.slice(0, GARDEES))
  const enAttente = (e) => e.tags.some((t) => t.startsWith('candidat-')) && maintenant - e.creee < CANDIDAT_JOURS * 86400e3
  return {
    depreciee: livrees[GARDEES - 1] && version(livrees[GARDEES - 1]),
    supprimer: etiquetees.filter((e) => !gardees.has(e) && !e.tags.some((t) => FIXES.includes(t)) && !enAttente(e)),
  }
}

const lancer = (commande, ...args) => execFileSync(commande, args, { encoding: 'utf8', maxBuffer: 64 << 20, stdio: ['ignore', 'pipe', 'pipe'] })
const pages = (chemin) => JSON.parse(lancer('gh', 'api', '--paginate', '--slurp', chemin)).flat()

function depot(agir) {
  const depot = `repos/${process.env.GITHUB_REPOSITORY}`
  const tags = lancer('git', 'ls-remote', '--tags', '--refs', 'origin').split('\n').filter(Boolean).map((l) => l.split('refs/tags/')[1])
  const { releases, tags: vieux } = perimes(tags, pages(`${depot}/releases?per_page=100`))
  for (const r of releases) agir(`release ${r.tag_name}`, () => lancer('gh', 'api', '-X', 'DELETE', `${depot}/releases/${r.id}`))
  for (const t of vieux) agir(`tag ${t}`, () => lancer('git', 'push', 'origin', '--delete', `refs/tags/${t}`))
}

function images(agir) {
  for (const nom of [...Object.keys(IMAGES), 'keycloak', 'estompe-ci']) {
    const chemin = `/user/packages/container/${nom}/versions`
    let entrees
    try {
      entrees = pages(`${chemin}?per_page=100`)
    } catch (e) {
      if (!`${e.stdout}${e.stderr}`.includes('Not Found')) throw e
      console.log(`${nom} : absente, ignorée`)
      continue
    }
    const { depreciee, supprimer } = trierImages(entrees)
    const image = `ghcr.io/plblsfr/${nom}`
    if (depreciee) agir(`${image}:${depreciee} marquée deprecated`, () => lancer('docker', 'buildx', 'imagetools', 'create', '--prefer-index=false', '-t', `${image}:deprecated`, `${image}:${depreciee}`))
    for (const { id, tags } of supprimer) agir(`${image} ${tags.join(', ')}`, () => lancer('gh', 'api', '-X', 'DELETE', `${chemin}/${id}`))
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const modes = { depot, images }
  const mode = modes[process.argv[2]]
  if (!mode) throw new Error('usage : ci-retention.mjs <depot|images> [--simuler]')
  const simuler = process.argv.includes('--simuler')
  mode((quoi, faire) => {
    console.log(`${simuler ? '[simulation] ' : ''}${quoi}`)
    if (simuler) return
    try {
      faire()
    } catch (e) {
      console.log(`::error::${quoi} : ${e.stderr || e.message}`)
      process.exitCode = 1
    }
  })
}
