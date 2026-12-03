// Versions de chaque élément, stockées dans .version à la racine et mises à jour par la CI à chaque fusion dans main :
//  - éléments d'Estompe (api, app) et services (security, aegis, entracte, sillon, sablier, regie, tirelire, griffon, quai, ui) ;
//  - les éléments concernés sont ceux dont un dossier a changé dans la fusion (ELEMENTS) ; pour un service, un fichier .md ne compte pas ;
//  - fusion d'une branche feat/… = minor +1 (patch remis à 0), tout autre = patch +1, sauf release/… (notes de version) qui ne change rien.
// Le nom de la branche est lu dans le sujet du commit de fusion de GitHub (« Merge pull request #1 from <compte>/feat/x »).
// Les fusions en attente (depuis le dernier commit de main qui a modifié .version) sont recalculées ensemble à chaque fusion.
// Pour une version majeure (ou pour repartir d'un autre numéro), il suffit de modifier la valeur dans .version à la main.
// Un élément absent de .version part de 0.0.0 : sa première fusion feat/ lui donne 0.1.0.

export const SERVICES_RUST = ['security', 'aegis', 'entracte', 'sillon', 'sablier', 'regie', 'tirelire', 'griffon', 'quai']
export const SERVICES = [...SERVICES_RUST, 'ui']

/** Éléments embarquant chaque dossier (chemins depuis la racine du dépôt, le premier qui correspond l'emporte) : le front et les apps Tauri forment l'élément app, api/commun est dans chaque service Rust, la console de Quai (web/quai-console et les écrans de packages/quai-ui) est embarquée dans le binaire quai ; l'app native (abandonnée) ne monte aucune version. */
const ELEMENTS = [
  ['api/commun/', SERVICES_RUST],
  ...SERVICES_RUST.map((s) => [`api/${s}/`, [s]]),
  ['packages/ui/', ['ui']],
  ['api/estompe/', ['api']],
  ['web/estompe/', ['app']],
  ['packages/quai-ui/', ['app', 'quai']],
  ['web/quai-console/', ['quai']],
  ['apps/estompe/natif/', []],
  ['apps/estompe/crates/client/', []],
  ['apps/estompe/crates/plateforme/', []],
  ['apps/estompe/crates/', ['app']],
  ['apps/estompe/windows/', ['app']],
  ['apps/estompe/android/', ['app']],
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

/** @param {string} v @param {string} subject sujet du commit de fusion */
export function bump(v, subject) {
  if (/\bfrom (?:[\w.-]+\/)?release\//.test(subject)) return v
  const [major, minor, patch] = v.split('.').map(Number)
  return /\bfrom (?:[\w.-]+\/)?feat\//.test(subject) ? `${major}.${minor + 1}.0` : `${major}.${minor}.${patch + 1}`
}

/** @param {Record<string, string>} versions contenu de .version @param {string} subject @param {string[]} files */
export function nextVersions(versions, subject, files) {
  const next = Object.fromEntries(Object.entries(versions).filter(([e]) => e !== 'natif'))
  for (const e of concerned(files)) next[e] = bump(versions[e] ?? '0.0.0', subject)
  return next
}

/** @param {Record<string, string>} versions contenu de .version sur main @param {{ subject: string, files: string[] }[]} fusions de la plus ancienne à la plus récente */
export function pendingVersions(versions, fusions) {
  return fusions.reduce((v, { subject, files }) => nextVersions(v, subject, files), versions)
}

/** Une entrée a du texte si elle a au moins une nouveauté ou un correctif. */
export const avecTexte = (r) => (r.new?.length ?? 0) + (r.fixes?.length ?? 0) > 0

const versionDesc = (a, b) => {
  const [a1, a2, a3] = a.version.split('.').map(Number)
  const [b1, b2, b3] = b.version.split('.').map(Number)
  return b1 - a1 || b2 - a2 || b3 - a3
}

/**
 * Notes de version de la PR de version : l'entrée de la version applis courante existe toujours (sans texte tant que personne n'en écrit),
 * le texte saisi dans la PR est gardé d'une mise à jour à l'autre, et les entrées vides d'anciennes versions sont retirées.
 * @param {{ version: string, date: string, new?: string[], fixes?: string[] }[]} base notes de main
 * @param {typeof base} branche notes de la PR de version (texte saisi), vide si la PR n'existe pas encore
 * @param {string} web version applis courante (.version)
 * @param {string} date AAAA-MM-JJ, pour une entrée créée
 */
export function fusionnerNotes(base, branche, web, date) {
  const parVersion = new Map()
  for (const r of base) if (!parVersion.has(r.version) || (avecTexte(r) && !avecTexte(parVersion.get(r.version)))) parVersion.set(r.version, r)
  for (const r of branche) if (avecTexte(r) && !avecTexte(parVersion.get(r.version) ?? {})) parVersion.set(r.version, r)
  if (!parVersion.has(web)) parVersion.set(web, { version: web, date, new: [], fixes: [] })
  return [...parVersion.values()]
    .filter((r) => avecTexte(r) || r.version === web)
    .map(({ version, date: d, new: nouveautes = [], fixes = [] }) => ({ version, date: d, new: nouveautes, fixes }))
    .sort(versionDesc)
}
