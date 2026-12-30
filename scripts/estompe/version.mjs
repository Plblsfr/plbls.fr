// Versions de chaque élément, stockées dans .version à la racine et montées une fois par livraison (PR de develop vers main) :
//  - éléments d'Estompe (api, app) et services (security, aegis, entracte, sablier, regie, tirelire, escale, pellicule, vigie, grenier, sentinelle, taniere, recyclarr, cross-seed, keycloak, ui), Virage (virage) et l'appli de Tanière (taniere-app) ;
//  - les éléments concernés sont ceux dont un dossier a changé dans la fusion (ELEMENTS) ; pour un service, un fichier .md ne compte pas ;
//  - fusions en attente (celles de develop depuis le dernier commit de main qui a modifié .version) comptées ensemble : minor +1 (patch remis à 0) si au moins une
//    branche feat/… a touché l'élément, sinon patch +1, quel que soit le nombre de fusions ; release/… (notes de version) ne compte pas.
// Le nom de la branche est lu dans le sujet du commit de fusion de GitHub (« Merge pull request #1 from <compte>/feat/x »).
// Pour une version majeure (ou pour repartir d'un autre numéro), il suffit de modifier la valeur dans .version à la main.
// Un élément absent de .version part de 0.0.0 : sa première fusion feat/ lui donne 0.1.0.

export const SERVICES_RUST = ['security', 'aegis', 'entracte', 'sablier', 'regie', 'tirelire', 'escale', 'pellicule', 'vigie', 'grenier', 'sentinelle', 'taniere']
export const MEDIAS = ['recyclarr', 'cross-seed']
export const SERVICES = [...SERVICES_RUST, ...MEDIAS, 'keycloak', 'ui']

/** Éléments embarquant chaque dossier (chemins depuis la racine du dépôt, le premier qui correspond l'emporte) : le front, sa bibliothèque de composants (packages/ui-svelte) et les apps Tauri forment l'élément app, api/commun est dans chaque service Rust . */
const ELEMENTS = [
  ['api/commun/', SERVICES_RUST],
  ...SERVICES_RUST.map((s) => [`api/${s}/`, [s]]),
  ...MEDIAS.map((s) => [`deploy/medias/${s}/`, [s]]),
  ['deploy/socle/keycloak/', ['keycloak']],
  ['web/vigie/', ['vigie']],
  ['web/taniere/', ['taniere']],
  ['packages/ui/', ['ui']],
  ['packages/ui-svelte/', ['app']],
  ['api/estompe/', ['api']],
  ['web/plbls/', ['app']],
  ['web/socle/', ['app']],
  ['web/apps/', ['app']],
  ['web/estompe/', ['app']],
  ['apps/estompe/crates/', ['app']],
  ['apps/estompe/windows/', ['app']],
  ['apps/estompe/android/', ['app']],
  ['apps/estompe/macos/', ['app']],
  ['apps/estompe/linux/', ['app']],
  ['apps/virage/', ['virage']],
  ['apps/taniere/', ['taniere-app']],
]

/** @param {string[]} files chemins modifiés par la fusion @returns {string[]} */
export function concerned(files) {
  const out = new Set()
  for (const f of files) {
    const elements = ELEMENTS.find(([dir]) => f.startsWith(dir))?.[1] ?? []
    elements.filter((e) => !(f.endsWith('.md') && SERVICES.includes(e))).forEach((e) => out.add(e))
  }
  return [...out]
}

/** @param {string} subject sujet du commit de fusion @returns {'minor' | 'patch' | null} */
export function niveau(subject) {
  if (/\bfrom (?:[\w.-]+\/)?release\//.test(subject)) return null
  return /\bfrom (?:[\w.-]+\/)?feat\//.test(subject) ? 'minor' : 'patch'
}

/** @param {string} v @param {'minor' | 'patch' | null} n */
function monter(v, n) {
  if (!n) return v
  const [major, minor, patch] = v.split('.').map(Number)
  return n === 'minor' ? `${major}.${minor + 1}.0` : `${major}.${minor}.${patch + 1}`
}

/** @param {string} v @param {string} subject sujet du commit de fusion */
export const bump = (v, subject) => monter(v, niveau(subject))

/** @param {Record<string, string>} versions contenu de .version sur main @param {{ subject: string, files: string[] }[]} fusions en attente */
export function pendingVersions(versions, fusions) {
  const niveaux = {}
  for (const { subject, files } of fusions) {
    const n = niveau(subject)
    if (n) for (const e of concerned(files)) niveaux[e] = niveaux[e] === 'minor' ? 'minor' : n
  }
  const next = { ...versions }
  for (const [e, n] of Object.entries(niveaux)) next[e] = monter(versions[e] ?? '0.0.0', n)
  return next
}

/** @param {Record<string, string>} versions contenu de .version @param {string} subject @param {string[]} files */
export const nextVersions = (versions, subject, files) => pendingVersions(versions, [{ subject, files }])
