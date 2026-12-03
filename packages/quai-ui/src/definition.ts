import type { Dependance, FichierConfig, Healthcheck, Origine, Port, Service, ServiceImport, Strategie, Volume } from './quai'

export type Redemarrage = 'no' | 'always' | 'unless-stopped' | 'on-failure'
export type GenreSonde = 'aucun' | 'CMD' | 'CMD-SHELL' | 'HTTP' | 'TCP'
export type ConditionDependance = 'started' | 'healthy'

export interface DefinitionService {
  name: string
  image: string
  tag: string
  command?: string[]
  env?: Record<string, string>
  volumes?: Volume[]
  networks?: string[]
  ports?: Port[]
  healthcheck?: Healthcheck
  strategy?: Strategie
  restart?: Redemarrage
  stop_timeout_s?: number
  drain_timeout_s?: number
  cap_drop?: string[]
  cap_add?: string[]
  no_new_privileges?: boolean
  read_only?: boolean
  tmpfs?: string[]
  user?: string
  files?: FichierConfig[]
  depends_on?: Dependance[]
  origin?: Origine
}

export const CHAMPS_DEFINITION = ['image', 'tag', 'command', 'env', 'volumes', 'networks', 'ports', 'healthcheck', 'strategy', 'restart', 'stop_timeout_s', 'drain_timeout_s', 'cap_drop', 'cap_add', 'no_new_privileges', 'read_only', 'tmpfs', 'user', 'files', 'depends_on', 'origin'] as const
export type ChampDefinition = (typeof CHAMPS_DEFINITION)[number]

export interface LigneEnv { cle: string; valeur: string }
export interface LigneVolume { source: string; target: string; read_only?: boolean; shared?: boolean }
export interface LignePort { ip: string; host: number | null; container: number | null; protocol?: 'tcp' | 'udp'; host_end: number | null; container_end: number | null }
export interface LigneFichier { target: string; content: string; mode: string }
export interface LigneDependance { service: string; condition?: ConditionDependance }
export interface FormHealthcheck { genre: GenreSonde; arguments: string[]; port: number | null; chemin: string; interval_s: number | null; timeout_s: number | null; retries: number | null; start_period_s: number | null }

export interface FormService {
  nom: string
  image: string
  tag: string
  commande: string[]
  env: LigneEnv[]
  volumes: LigneVolume[]
  reseaux: string[]
  ports: LignePort[]
  sonde: FormHealthcheck
  strategie: Strategie
  redemarrage: Redemarrage
  delai_arret_s: number | null
  delai_drainage_s: number | null
  cap_drop: string[]
  cap_add: string[]
  sans_nouveaux_privileges: boolean
  racine_lecture_seule: boolean
  tmpfs: string[]
  utilisateur: string
  fichiers: LigneFichier[]
  dependances: LigneDependance[]
  origine: Origine | null
  presents: ChampDefinition[]
}

export type ChampFormulaire = 'general' | 'nom' | 'image' | 'tag' | 'commande' | 'env' | 'volumes' | 'reseaux' | 'ports' | 'sonde' | 'strategie' | 'redemarrage' | 'delais' | 'durcissement' | 'fichiers' | 'dependances'
export interface ErreurChamp { champ: ChampFormulaire; message: string }

export const REDEMARRAGES: { id: Redemarrage; label: string }[] = [
  { id: 'unless-stopped', label: 'Sauf arrêt voulu (unless-stopped)' },
  { id: 'always', label: 'Toujours (always)' },
  { id: 'on-failure', label: 'En cas d’échec (on-failure)' },
  { id: 'no', label: 'Jamais (no)' },
]
export const GENRES_SONDE: { id: GenreSonde; label: string }[] = [
  { id: 'aucun', label: 'Aucun' },
  { id: 'HTTP', label: 'HTTP (sondé par Quai)' },
  { id: 'TCP', label: 'TCP (sondé par Quai)' },
  { id: 'CMD', label: 'CMD (dans le conteneur)' },
  { id: 'CMD-SHELL', label: 'CMD-SHELL (sh -c dans le conteneur)' },
]
export const DEFAUTS = { strategie: 'recreation' as Strategie, redemarrage: 'unless-stopped' as Redemarrage, delai_arret_s: 10, delai_drainage_s: 30, interval_s: 10, timeout_s: 5, retries: 3, start_period_s: 0, ip: '127.0.0.1', mode: '444' }
export const CHAMPS_AVANCES: ChampFormulaire[] = ['commande', 'redemarrage', 'delais', 'durcissement', 'fichiers', 'dependances']

const SUFFIXES_SECRETS = ['_KEY', '_SECRET', '_TOKEN', '_PASSWORD', '_PASS']
const NOM_SERVICE = /^[a-z0-9](?:[a-z0-9-]{0,46}[a-z0-9])?$/
const TAG = /^[A-Za-z0-9_][A-Za-z0-9_.-]{0,127}$/
const CLE_VARIABLE = /^[A-Za-z_][A-Za-z0-9_]*$/
const NOM_SIMPLE = /^[A-Za-z0-9][A-Za-z0-9_.-]*$/
const CAPACITE = /^[A-Z][A-Z0-9_]{0,63}$/
const PARTIE_UTILISATEUR = /^[a-z0-9_.][a-z0-9_.-]{0,63}$/
const SOCKETS_DOCKER = ['/var/run/docker.sock', '/run/docker.sock']

const sondeVide = (): FormHealthcheck => ({ genre: 'aucun', arguments: [''], port: null, chemin: '', interval_s: null, timeout_s: null, retries: null, start_period_s: null })

function lireSonde(h: Healthcheck | null | undefined): FormHealthcheck {
  if (!h?.test?.length) return sondeVide()
  const [genre, ...reste] = h.test
  const reglages = { interval_s: h.interval_s ?? null, timeout_s: h.timeout_s ?? null, retries: h.retries ?? null, start_period_s: h.start_period_s ?? null }
  if (genre === 'HTTP' || genre === 'TCP') return { ...sondeVide(), ...reglages, genre, port: Number(reste[0]) || null, chemin: genre === 'HTTP' ? (reste[1] ?? '') : '' }
  if (genre === 'CMD' || genre === 'CMD-SHELL') return { ...sondeVide(), ...reglages, genre, arguments: reste.length ? [...reste] : [''] }
  return { ...sondeVide(), ...reglages, genre: 'CMD', arguments: [...h.test] }
}

export function formulaireService(s?: Partial<Service> | Partial<DefinitionService> | null): FormService {
  const presents = CHAMPS_DEFINITION.filter((c) => s && (s as Record<string, unknown>)[c] !== undefined && (s as Record<string, unknown>)[c] !== null)
  return {
    nom: s?.name ?? '',
    image: s?.image ?? '',
    tag: s?.tag ?? '',
    commande: s?.command?.length ? [...s.command] : [],
    env: Object.entries(s?.env ?? {}).map(([cle, valeur]) => ({ cle, valeur })),
    volumes: (s?.volumes ?? []).map((v) => ({ source: v.source, target: v.target, ...(v.read_only !== undefined ? { read_only: v.read_only } : {}), ...(v.shared ? { shared: true } : {}) })),
    reseaux: [...(s?.networks ?? [])],
    ports: (s?.ports ?? []).map((p) => ({ ip: p.ip ?? '', host: p.host, container: p.container, ...(p.protocol ? { protocol: p.protocol as 'tcp' | 'udp' } : {}), host_end: p.host_end ?? null, container_end: p.container_end ?? null })),
    sonde: lireSonde(s?.healthcheck),
    strategie: s?.strategy ?? DEFAUTS.strategie,
    redemarrage: (s?.restart as Redemarrage | undefined) ?? DEFAUTS.redemarrage,
    delai_arret_s: s?.stop_timeout_s ?? null,
    delai_drainage_s: s?.drain_timeout_s ?? null,
    cap_drop: [...(s?.cap_drop ?? [])],
    cap_add: [...(s?.cap_add ?? [])],
    sans_nouveaux_privileges: s?.no_new_privileges ?? false,
    racine_lecture_seule: s?.read_only ?? false,
    tmpfs: [...(s?.tmpfs ?? [])],
    utilisateur: s?.user ?? '',
    fichiers: (s?.files ?? []).map((f) => ({ target: f.target, content: f.content, mode: f.mode === undefined ? '' : f.mode.toString(8) })),
    dependances: (s?.depends_on ?? []).map((d) => ({ service: d.service, ...(d.condition ? { condition: d.condition } : {}) })),
    origine: s?.origin ? { ...s.origin } : null,
    presents,
  }
}

const net = (t: string) => t.trim()
const remplis = (l: string[]) => l.map(net).filter(Boolean)
const avecNombre = (n: number | null): n is number => n !== null && n !== undefined && !Number.isNaN(n)
const siRempli = (l: string[]) => (l.some((a) => a !== '') ? [...l] : [])

function sondeEnTest(s: FormHealthcheck): Healthcheck | undefined {
  if (s.genre === 'aucun') return undefined
  const test = s.genre === 'HTTP' ? ['HTTP', String(s.port ?? ''), ...(net(s.chemin) ? [net(s.chemin)] : [])]
    : s.genre === 'TCP' ? ['TCP', String(s.port ?? '')]
      : [s.genre, ...siRempli(s.arguments)]
  const h: Healthcheck = { test }
  if (avecNombre(s.interval_s)) h.interval_s = s.interval_s
  if (avecNombre(s.timeout_s)) h.timeout_s = s.timeout_s
  if (avecNombre(s.retries)) h.retries = s.retries
  if (avecNombre(s.start_period_s)) h.start_period_s = s.start_period_s
  return h
}

const ligneVide = {
  env: (l: LigneEnv) => !l.cle.trim() && !l.valeur,
  volume: (l: LigneVolume) => !l.source.trim() && !l.target.trim(),
  port: (l: LignePort) => !avecNombre(l.host) && !avecNombre(l.container) && !avecNombre(l.host_end) && !avecNombre(l.container_end),
  fichier: (l: LigneFichier) => !l.target.trim() && !l.content,
  dependance: (l: LigneDependance) => !l.service.trim(),
}

export function definitionDuFormulaire(f: FormService): DefinitionService {
  const d: DefinitionService = { name: net(f.nom), image: net(f.image), tag: net(f.tag) }
  const garder = (c: ChampDefinition, utile: boolean) => utile || f.presents.includes(c)
  const commande = siRempli(f.commande)
  if (commande.length) d.command = commande
  const env = f.env.filter((l) => !ligneVide.env(l))
  if (garder('env', env.length > 0)) d.env = Object.fromEntries(env.map((l) => [net(l.cle), l.valeur]))
  const volumes = f.volumes.filter((l) => !ligneVide.volume(l))
  if (garder('volumes', volumes.length > 0)) d.volumes = volumes.map((v) => ({ source: net(v.source), target: net(v.target), ...(v.read_only !== undefined ? { read_only: v.read_only } : {}), ...(v.shared ? { shared: true } : {}) }))
  const reseaux = remplis(f.reseaux)
  if (garder('networks', reseaux.length > 0)) d.networks = reseaux
  const ports = f.ports.filter((l) => !ligneVide.port(l))
  if (garder('ports', ports.length > 0)) {
    d.ports = ports.map((p) => {
      const sortie: Port = { host: p.host ?? 0, container: p.container ?? 0 }
      if (p.protocol) sortie.protocol = p.protocol
      if (net(p.ip)) sortie.ip = net(p.ip)
      if (avecNombre(p.host_end)) sortie.host_end = p.host_end
      if (avecNombre(p.container_end)) sortie.container_end = p.container_end
      return sortie
    })
  }
  const sonde = sondeEnTest(f.sonde)
  if (sonde) d.healthcheck = sonde
  if (garder('strategy', f.strategie !== DEFAUTS.strategie)) d.strategy = f.strategie
  if (garder('restart', f.redemarrage !== DEFAUTS.redemarrage)) d.restart = f.redemarrage
  if (avecNombre(f.delai_arret_s)) d.stop_timeout_s = f.delai_arret_s
  if (avecNombre(f.delai_drainage_s)) d.drain_timeout_s = f.delai_drainage_s
  const capDrop = remplis(f.cap_drop)
  if (garder('cap_drop', capDrop.length > 0)) d.cap_drop = capDrop
  const capAdd = remplis(f.cap_add)
  if (garder('cap_add', capAdd.length > 0)) d.cap_add = capAdd
  if (garder('no_new_privileges', f.sans_nouveaux_privileges)) d.no_new_privileges = f.sans_nouveaux_privileges
  if (garder('read_only', f.racine_lecture_seule)) d.read_only = f.racine_lecture_seule
  const tmpfs = remplis(f.tmpfs)
  if (garder('tmpfs', tmpfs.length > 0)) d.tmpfs = tmpfs
  if (net(f.utilisateur)) d.user = net(f.utilisateur)
  const fichiers = f.fichiers.filter((l) => !ligneVide.fichier(l))
  if (garder('files', fichiers.length > 0)) d.files = fichiers.map((x) => ({ target: net(x.target), content: x.content, ...(net(x.mode) ? { mode: Number.parseInt(net(x.mode), 8) } : {}) }))
  const deps = f.dependances.filter((l) => !ligneVide.dependance(l))
  if (garder('depends_on', deps.length > 0)) d.depends_on = deps.map((x) => ({ service: net(x.service), ...(x.condition ? { condition: x.condition } : {}) }))
  if (f.origine) d.origin = { ...f.origine }
  return d
}

export const nomServiceValide = (n: string) => NOM_SERVICE.test(n) && n !== 'commun'
export const cleSecrete = (k: string) => SUFFIXES_SECRETS.some((s) => k.toUpperCase().endsWith(s))
const cheminAbsolu = (c: string) => c.startsWith('/') && !c.split('/').includes('..') && !c.includes('\0')
const portValide = (p: number | null | undefined) => Number.isInteger(p) && (p as number) >= 1 && (p as number) <= 65535
const sansBarre = (c: string) => c.replace(/\/+$/, '')

function erreurInterpolation(t: string): string | null {
  let reste = t
  for (let i = reste.indexOf('$'); i !== -1; i = reste.indexOf('$')) {
    const apres = reste.slice(i + 1)
    if (apres.startsWith('$')) { reste = apres.slice(1); continue }
    if (!apres.startsWith('{')) { reste = apres; continue }
    const fin = apres.indexOf('}')
    if (fin === -1) return '« } » manquante après « ${ »'
    const nom = apres.slice(1, fin)
    if (!CLE_VARIABLE.test(nom)) return `\${NOM} attendu, « \${${nom}} » refusé (ni défaut ni opérateur ; « $$ » pour un « $ »)`
    reste = apres.slice(fin + 1)
  }
  return null
}

export function validerService(f: FormService, creation: boolean): ErreurChamp[] {
  const e: ErreurChamp[] = []
  const ajouter = (champ: ChampFormulaire, message: string) => e.push({ champ, message })
  const d = definitionDuFormulaire(f)
  if (creation && !nomServiceValide(d.name)) ajouter('nom', d.name === 'commun' ? 'Nom : « commun » est réservé au coffre.' : 'Nom : 1 à 48 caractères parmi a-z, 0-9 et « - », sans « - » au bord.')
  const dernier = d.image.split('/').pop() ?? ''
  if (!d.image) ajouter('image', 'Image : obligatoire.')
  else if (dernier.includes(':')) ajouter('image', 'Image : sans tag, il va dans le champ Tag.')
  else if (!/^[a-z0-9._/:-]+$/.test(d.image) || d.image.split('/').some((s) => !s) || d.image.length > 255) ajouter('image', 'Image : minuscules, chiffres, « . _ - / », comme ghcr.io/plblsfr/web.')
  if (!TAG.test(d.tag)) ajouter('tag', 'Tag : lettres, chiffres, « _ . - », 128 caractères au plus, comme v1.2.0.')
  if (f.commande.length && !d.command) ajouter('commande', 'Commande : au moins un argument, ou aucune ligne pour garder celle de l’image.')
  for (const a of d.command ?? []) { const m = erreurInterpolation(a); if (m) ajouter('commande', `Commande : ${m}`) }
  const cles = new Set<string>()
  for (const l of f.env.filter((x) => !ligneVide.env(x))) {
    const k = net(l.cle)
    if (!CLE_VARIABLE.test(k)) ajouter('env', `Variables : nom invalide « ${k} » (lettres, chiffres, _, sans chiffre en tête).`)
    else if (cles.has(k)) ajouter('env', `Variables : ${k} en double.`)
    cles.add(k)
    const m = erreurInterpolation(l.valeur)
    if (m) ajouter('env', `Variables : ${k} : ${m}`)
  }
  const cibles = new Set<string>()
  for (const v of f.volumes.filter((x) => !ligneVide.volume(x))) {
    const source = net(v.source)
    const cible = net(v.target)
    if (!cheminAbsolu(cible) || cible === '/') ajouter('volumes', `Volumes : point de montage absolu attendu, autre que / (${cible || 'vide'}).`)
    else if (cibles.has(sansBarre(cible))) ajouter('volumes', `Volumes : ${cible} monté deux fois.`)
    cibles.add(sansBarre(cible))
    if (!source) ajouter('volumes', `Volumes : source manquante pour ${cible}.`)
    else if (source.startsWith('/')) {
      if (source === '/' || !cheminAbsolu(source)) ajouter('volumes', `Volumes : chemin de l’hôte refusé (${source}).`)
      else if (SOCKETS_DOCKER.includes(sansBarre(source))) ajouter('volumes', 'Volumes : le socket Docker ne se monte pas dans un service.')
    } else if (!NOM_SIMPLE.test(source) || source.length < 2 || source.length > 128) ajouter('volumes', `Volumes : nom de volume refusé (${source}) : 2 à 128 caractères, lettres, chiffres, « _ . - ».`)
  }
  const reseaux = new Set<string>()
  for (const r of remplis(f.reseaux)) {
    if (!NOM_SIMPLE.test(r) || r.length > 64 || r === 'host' || r === 'none') ajouter('reseaux', `Réseaux : « ${r} » refusé.`)
    else if (reseaux.has(r)) ajouter('reseaux', `Réseaux : ${r} en double.`)
    reseaux.add(r)
  }
  const publies = new Set<string>()
  for (const p of d.ports ?? []) {
    if (!portValide(p.host) || !portValide(p.container)) { ajouter('ports', 'Ports : numéros de 1 à 65535 sur l’hôte et dans le conteneur.'); continue }
    if (p.ip && !/^[0-9a-fA-F.:]+$/.test(p.ip)) ajouter('ports', `Ports : adresse IP invalide (${p.ip}).`)
    const avecFinHote = p.host_end !== undefined
    if (avecFinHote !== (p.container_end !== undefined)) ajouter('ports', 'Ports : une plage a une fin sur l’hôte et dans le conteneur.')
    else if (avecFinHote) {
      const h = (p.host_end as number) - p.host
      const c = (p.container_end as number) - p.container
      if (!portValide(p.host_end) || !portValide(p.container_end) || h < 0 || c < 0) ajouter('ports', `Ports : plage ${p.host}-${p.host_end} invalide.`)
      else if (h !== c) ajouter('ports', `Ports : plages de longueurs différentes (${p.host}-${p.host_end} et ${p.container}-${p.container_end}).`)
      else if (h + 1 > 1000) ajouter('ports', 'Ports : plage de 1000 ports au plus.')
    }
    for (let n = p.host; n <= (avecFinHote && portValide(p.host_end) ? (p.host_end as number) : p.host) && n - p.host < 1000; n++) {
      const cle = `${p.ip ?? DEFAUTS.ip}|${n}|${p.protocol ?? 'tcp'}`
      if (publies.has(cle)) { ajouter('ports', `Ports : port ${n} publié deux fois.`); break }
      publies.add(cle)
    }
  }
  if (f.strategie === 'bleu-vert' && d.ports?.length) ajouter('strategie', 'Bleu-vert : aucun port publié sur l’hôte (deux conteneurs tournent pendant la bascule) ; passer par le proxy, ou choisir Recréation.')
  const ecrits = volumesNonPartageables(f)
  if (f.strategie === 'bleu-vert' && ecrits.length) ajouter('strategie', `Bleu-vert : volume en écriture (${ecrits.join(', ')}), ouvert par deux conteneurs pendant la bascule ; une base de données s’y corrompt. Lecture seule, « Partagé entre versions » pour un cache ou SQLite, ou Recréation.`)
  const s = f.sonde
  if (s.genre === 'HTTP' || s.genre === 'TCP') {
    if (!portValide(s.port)) ajouter('sonde', 'Healthcheck : port de 1 à 65535.')
    if (s.genre === 'HTTP' && net(s.chemin) && (!net(s.chemin).startsWith('/') || /\s/.test(net(s.chemin)))) ajouter('sonde', 'Healthcheck : chemin HTTP absolu, sans espace (/health).')
  } else if (s.genre !== 'aucun' && (d.healthcheck?.test.length ?? 0) < 2) ajouter('sonde', 'Healthcheck : la commande à lancer dans le conteneur.')
  if (s.genre !== 'aucun') {
    if ((avecNombre(s.interval_s) && s.interval_s < 1) || (avecNombre(s.timeout_s) && s.timeout_s < 1)) ajouter('sonde', 'Healthcheck : intervalle et délai d’au moins 1 s.')
    if (avecNombre(s.retries) && (s.retries < 1 || s.retries > 100)) ajouter('sonde', 'Healthcheck : de 1 à 100 essais.')
    if (avecNombre(s.start_period_s) && s.start_period_s < 0) ajouter('sonde', 'Healthcheck : période de démarrage positive.')
  }
  if (avecNombre(f.delai_arret_s) && (f.delai_arret_s < 0 || f.delai_arret_s > 600)) ajouter('delais', 'Délai d’arrêt : de 0 à 600 s.')
  if (avecNombre(f.delai_drainage_s) && (f.delai_drainage_s < 0 || f.delai_drainage_s > 3600)) ajouter('delais', 'Délai de drainage : de 0 à 3600 s (1 h).')
  for (const [nom, liste] of [['cap_drop', d.cap_drop ?? []], ['cap_add', d.cap_add ?? []]] as const) {
    for (const c of liste) if (!CAPACITE.test(c)) ajouter('durcissement', `${nom} : capacité invalide (${c}), en majuscules comme NET_BIND_SERVICE.`)
  }
  for (const t of d.tmpfs ?? []) {
    const [chemin] = t.split(':')
    if (!cheminAbsolu(chemin) || chemin === '/' || chemin.includes(',')) ajouter('durcissement', `tmpfs : chemin absolu attendu (${chemin}).`)
    else if (cibles.has(sansBarre(chemin))) ajouter('durcissement', `tmpfs : ${chemin} déjà monté.`)
    cibles.add(sansBarre(chemin))
  }
  if (d.user && (d.user.split(':').length > 2 || !d.user.split(':').every((p) => PARTIE_UTILISATEUR.test(p)))) ajouter('durcissement', `user : « uid », « uid:gid » ou nom attendu (${d.user}).`)
  if ((d.files?.length ?? 0) > 32) ajouter('fichiers', 'Fichiers : 32 au plus.')
  for (const x of f.fichiers.filter((l) => !ligneVide.fichier(l))) {
    const cible = net(x.target)
    if (!cheminAbsolu(cible) || cible === '/' || cible.endsWith('/')) ajouter('fichiers', `Fichiers : chemin absolu d’un fichier attendu (${cible || 'vide'}).`)
    else if (cibles.has(cible)) ajouter('fichiers', `Fichiers : ${cible} déjà monté.`)
    cibles.add(cible)
    if (new TextEncoder().encode(x.content).length > 1 << 20) ajouter('fichiers', `Fichiers : ${cible} dépasse 1 Mio.`)
    if (net(x.mode) && (!/^[0-7]{1,3}$/.test(net(x.mode)))) ajouter('fichiers', `Fichiers : mode en octal de 0 à 777 pour ${cible} (444 par défaut).`)
  }
  const deps = new Set<string>()
  for (const x of d.depends_on ?? []) {
    if (!nomServiceValide(x.service)) ajouter('dependances', `Dépendances : nom de service invalide (${x.service}).`)
    else if (x.service === d.name) ajouter('dependances', 'Dépendances : un service ne dépend pas de lui-même.')
    else if (deps.has(x.service)) ajouter('dependances', `Dépendances : ${x.service} en double.`)
    deps.add(x.service)
  }
  return e
}

const PREFIXES: [string, ChampFormulaire][] = [
  ['name', 'nom'], ['image', 'image'], ['tag', 'tag'], ['command', 'commande'], ['env', 'env'], ['volumes', 'volumes'], ['networks', 'reseaux'], ['ports', 'ports'],
  ['healthcheck', 'sonde'], ['strategy', 'strategie'], ['stop_timeout_s', 'delais'], ['drain_timeout_s', 'delais'], ['cap_drop', 'durcissement'], ['cap_add', 'durcissement'],
  ['tmpfs', 'durcissement'], ['user', 'durcissement'], ['files', 'fichiers'], ['depends_on', 'dependances'],
]

export function champErreurServeur(code: string, message: string): ChampFormulaire {
  if (code === 'service_exists') return 'nom'
  const tete = message.trim().split(/[\s:]/)[0]
  return PREFIXES.find(([p]) => p === tete)?.[1] ?? 'general'
}

export const variablesSecretes = (f: FormService) => f.env.map((l) => net(l.cle)).filter((k) => k && cleSecrete(k))

export function composeComplet(t: string): string {
  if (!t.trim() || /^services[ \t]*:/m.test(t)) return t
  return `services:\n${t.split('\n').map((l) => (l.trim() ? `  ${l}` : l)).join('\n')}`
}

export function formulaireDepuisCompose(s: ServiceImport, nom?: string): FormService {
  const f = formulaireService(s.definition)
  f.nom = nom ?? s.name
  return f
}

export function referencesCoffre(f: FormService): string[] {
  const noms = new Set<string>()
  for (const t of [...f.commande, ...f.env.map((l) => l.valeur)]) {
    for (const m of t.replaceAll('$$', '').matchAll(/\$\{([A-Za-z_][A-Za-z0-9_]*)\}/g)) noms.add(m[1])
  }
  return [...noms].sort()
}

export const volumesNonPartageables = (f: FormService) => f.volumes.filter((v) => !ligneVide.volume(v) && !v.read_only && !v.shared).map((v) => net(v.source) || net(v.target))
