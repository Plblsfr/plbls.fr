import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { lireVariables, nomCourt } from './check-variables.mjs'
import { composantsModifies } from './ci-plan.mjs'
import { corpsSection } from './ci-notes.mjs'
import { CHANGELOG, entreesEnAttente, LIGNE_MAX, RUBRIQUES, sectionEnAttente } from './estompe/changelog.mjs'

const UNE_MAX = 3
const LIGNES_MAX = 30
const PILOTE = 'taniere'
const PREMIERS = [PILOTE, 'redis', 'auth-gateway', 'aegis']
const DERNIER = 'web'
const RIEN = 'Rien à faire.'
const SANS_CHANGEMENT = 'Aucun changement visible.'
const SECTIONS = ['Changelog', 'Note de version (JSON)', 'Déploiement']
const ETAPES = ['1. Préparer', "2. Déployer, dans l'ordre", '3. Finir']
const COMPOSE = /^deploy\/(?:(?:applis|medias|socle)\/|[^/]+\/docker-compose\.)([^/]+)\.yml$/

export function note(version, entrees) {
  const lignes = (cle) => entrees.flatMap((e) => e.note).filter((n) => n.rubrique === cle).map((n) => n.texte)
  const une = lignes('highlights')
  return {
    version, title: '', intro: '', warning: '',
    highlights: une.slice(0, UNE_MAX), new: [...une.slice(UNE_MAX), ...lignes('new')], improvements: lignes('improvements'), fixes: lignes('fixes'),
  }
}

const valeurs = (env) => new Set([...env.matchAll(/^([A-Z][A-Z0-9_]*)=(.+)$/gm)].map((m) => m[1]))

export function variables(service, compose, { env, fiches }) {
  const listees = [...compose.matchAll(/^ {6}- ([A-Z][A-Z0-9_]*)$/gm)].map((m) => m[1])
  const chargees = /^ {4}env_file: /m.test(compose) ? [...lireVariables(fiches)].filter(([nom, f]) => f.services.includes(nomCourt(service)) && !compose.includes(`\${${nom}:-`) && !env.match(new RegExp(`^${nom}=`, 'm'))).map(([nom]) => nom) : []
  const parNom = [...listees, ...chargees].filter((v) => !valeurs(env).has(v))
  const interpolees = [...compose.matchAll(/\$\{([A-Z][A-Z0-9_]*)(?::?\?[^}]*)?\}/g)].map((m) => m[1])
  return [...new Set([...parNom, ...interpolees])]
}

export function detail(variable, fiches, exemples) {
  const exemple = exemples.match(new RegExp(`^${variable}=(.+)$`, 'm'))?.[1] ?? ''
  return [fiches.get(variable)?.role, exemple && !exemple.includes('{{') ? `\`${exemple}\`` : ''].filter(Boolean).join(', ')
}

export function preparation(avant, apres, exemples, lien = '') {
  const services = [...new Set([...Object.keys(avant.composes), ...Object.keys(apres.composes)])].sort()
  const fiches = lireVariables(apres.fiches)
  const demande = (etat, s) => (etat.composes[s] ? variables(s, etat.composes[s].texte, etat) : [])
  return services.flatMap((s) => {
    const [ancien, nouveau] = [avant.composes[s], apres.composes[s]]
    if (!nouveau) return [`- [ ] \`${s}\` : supprimer la ressource`]
    const ajoutees = demande(apres, s).filter((v) => !demande(avant, s).includes(v))
    if (ancien?.texte === nouveau.texte && !ajoutees.length) return []
    const compose = lien ? `[compose](${lien}/${nouveau.chemin})` : `compose \`${nouveau.chemin}\``
    const geste = !ancien ? `créer la ressource avec son ${compose}` : ancien.texte === nouveau.texte ? '' : `recopier son ${compose}`
    const suite = ajoutees.map((v) => {
      const modele = services.find((a) => a !== s && demande(avant, a).includes(v) && demande(apres, a).includes(v))
      const precision = modele ? `même valeur que dans \`${modele}\`` : detail(v, fiches, exemples)
      return `\n  - \`${v}\`${precision ? ` : ${precision}` : ''}`
    })
    const ajout = suite.length ? 'renseigner :' : ''
    return [`- [ ] \`${s}\` : ${[geste, ajout].filter(Boolean).join(', puis ')}${suite.join('')}`]
  })
}

export function ordre(avant, apres, composants) {
  const versions = Object.fromEntries(composants.flatMap((c) => c.images.map((i) => [i, c.version])))
  const livres = Object.entries(apres.composes).flatMap(([s, { texte }]) => {
    const version = versions[texte.match(/^ {4}image: \S+?\/([a-z0-9-]+):\$\{/m)?.[1]]
    return version || avant.composes[s]?.texte !== texte ? [{ s, texte: `\`${s}\`${version ? ` ${version}` : ''}${s === PILOTE ? ', depuis Coolify ; la suite, composes compris, peut se faire dans Tanière › Déploiement' : ''}` }] : []
  }).sort((a, b) => a.s.localeCompare(b.s))
  const milieu = livres.filter(({ s }) => !PREMIERS.includes(s) && s !== DERNIER)
  return [
    ...PREMIERS.flatMap((p) => livres.filter(({ s }) => s === p)).map((l) => l.texte),
    ...(milieu.length ? [`${milieu.length > 1 ? 'Ensemble : ' : ''}${milieu.map((l) => l.texte).join(', ')}`] : []),
    ...livres.filter(({ s }) => s === DERNIER).map((l) => l.texte),
  ].map((t) => `- [ ] ${t}`)
}

export function description({ section, version, entrees, composants, preparer, deployer }) {
  const json = note(version, entrees)
  const consignes = (moment) => entrees.flatMap((e) => e.deploiement).filter((d) => d.moment === moment).map((d) => `- [ ] ${d.texte[0].toUpperCase()}${d.texte.slice(1)}`)
  const aPublier = Object.values(RUBRIQUES).some((cle) => json[cle].length)
  const etapes = [
    [...preparer, ...consignes('Avant')],
    deployer,
    [...consignes('Après'), ...(aPublier ? ['- [ ] Importer la note de version dans Plbls › Administration › Nouveautés'] : [])],
  ]
  return [
    `## ${SECTIONS[0]}`,
    corpsSection(section, '### ') || SANS_CHANGEMENT,
    ...(composants.length ? [`Versions : ${composants.map((c) => `${c.nom} ${c.version}`).join(', ')}`] : []),
    `## ${SECTIONS[1]}`,
    `\`\`\`json\n${JSON.stringify(json, null, 2)}\n\`\`\``,
    `## ${SECTIONS[2]}`,
    ...etapes.flatMap((lignes, i) => [`### ${ETAPES[i]}`, lignes.join('\n') || RIEN]),
  ].join('\n\n') + '\n'
}

function erreursNote(texte) {
  let json
  try { json = JSON.parse(texte.match(/^```json\n([\s\S]*?)\n```$/)?.[1]) } catch { return ['note de version : un seul bloc ```json lisible attendu'] }
  const erreurs = /^\d+\.\d+\.\d+$/.test(json?.version ?? '') ? [] : ['note de version : « version » attendue au format X.Y.Z']
  for (const cle of Object.values(RUBRIQUES)) {
    const max = cle === 'highlights' ? UNE_MAX : LIGNES_MAX
    if (!Array.isArray(json?.[cle])) erreurs.push(`note de version : « ${cle} » doit être une liste`)
    else if (json[cle].length > max) erreurs.push(`note de version : « ${cle} » a ${json[cle].length} lignes, ${max} au plus`)
    else if (json[cle].some((l) => typeof l !== 'string' || !l || l.length > LIGNE_MAX)) erreurs.push(`note de version : « ${cle} », ${LIGNE_MAX} caractères au plus par ligne`)
  }
  return erreurs
}

export function erreursLivraison(texte) {
  const decoupe = (t, niveau) => t.split(new RegExp(`^${niveau} `, 'm')).slice(1).map((s) => [s.split('\n')[0].trim(), s.split('\n').slice(1).join('\n').trim()])
  const sections = decoupe((texte ?? '').replaceAll('\r\n', '\n'), '##')
  const titres = (attendus, trouves, quoi) => (attendus.join('\n') === trouves.map(([t]) => t).join('\n') ? [] : [`${quoi} attendues, dans cet ordre : ${attendus.join(' ; ')} (écrites par livraison.yml quelques minutes après l'ouverture)`])
  const manque = titres(SECTIONS, sections, 'sections')
  if (manque.length) return manque
  const [[, changelog], [, json], [, deploiement]] = sections
  const etapes = decoupe(deploiement, '###')
  return [
    ...(changelog.startsWith(SANS_CHANGEMENT) || /^- \*\*.+\*\*/m.test(changelog) ? [] : ['changelog vide']),
    ...erreursNote(json),
    ...titres(ETAPES, etapes, 'étapes de déploiement'),
    ...etapes.filter(([, t]) => t !== RIEN && !/^- \[[ x]\] /.test(t)).map(([t]) => `étape « ${t} » : une liste de cases à cocher, ou « ${RIEN} »`),
  ]
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const base = process.argv[2]
  if (!base) throw new Error('usage : livraison.mjs <révision de main avant la livraison>')
  const git = (...args) => execFileSync('git', args, { encoding: 'utf8', maxBuffer: 64 << 20 })
  const etat = (fichiers, lire) => ({
    env: lire('plbls.env'),
    fiches: fichiers.includes('variables.toml\n') ? lire('variables.toml') : '',
    composes: Object.fromEntries(fichiers.trim().split('\n').filter((f) => COMPOSE.test(f)).map((f) => [f.match(COMPOSE)[1], { chemin: f, texte: lire(f) }])),
  })
  const avant = etat(git('ls-tree', '-r', '--name-only', base, 'deploy/', 'variables.toml'), (f) => git('show', `${base}:${f}`))
  const apres = etat(git('ls-files', 'deploy/', 'variables.toml'), (f) => readFileSync(f, 'utf8'))
  const exemples = git('ls-files', 'deploy/.env.example', 'deploy/*/.env.example').trim().split('\n').map((f) => readFileSync(f, 'utf8')).join('\n')
  const { GITHUB_SERVER_URL: serveur, GITHUB_REPOSITORY: depot } = process.env
  const composants = composantsModifies(base)
  const texte = description({
    section: sectionEnAttente(readFileSync(CHANGELOG, 'utf8'), git('show', `${base}:${CHANGELOG}`)),
    version: JSON.parse(readFileSync('.version', 'utf8')).app,
    entrees: entreesEnAttente(),
    composants,
    preparer: preparation(avant, apres, exemples, serveur && depot ? `${serveur}/${depot}/blob/main` : ''),
    deployer: ordre(avant, apres, composants),
  })
  const erreurs = erreursLivraison(texte)
  if (erreurs.length) throw new Error(erreurs.join('\n'))
  process.stdout.write(texte)
}
