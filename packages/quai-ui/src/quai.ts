import type { DefinitionService } from './definition'
import { flux, requete, type NomIconeQuai } from './hote'

export interface QuaiDroits { read: boolean; operate: boolean; admin: boolean }
export interface QuaiMe { sub: string; name: string; email: string; permissions: QuaiDroits }

export type Tone = 'ok' | 'att' | 'dgr' | 'info' | ''
export type Strategie = 'bleu-vert' | 'recreation'

export interface Conteneur { id: string; name: string; state: string; health: string | null; up_to_date: boolean }
export interface ConteneurOrigine { id: string; name: string; image: string; state: string; status?: string; health: string | null; created?: number | string }
export interface Volume { source: string; target: string; read_only?: boolean; shared?: boolean }
export interface Port { host: number; container: number; protocol?: string; ip?: string; host_end?: number; container_end?: number }
export interface FichierConfig { target: string; content: string; mode?: number }
export interface Dependance { service: string; condition?: 'started' | 'healthy' }
export interface Origine { project: string; service: string }
export interface Healthcheck { test: string[]; interval_s?: number; timeout_s?: number; retries?: number; start_period_s?: number }
export interface Service {
  name: string
  image: string
  tag: string
  command?: string[] | null
  env?: Record<string, string>
  volumes?: Volume[]
  networks?: string[]
  ports?: Port[]
  healthcheck?: Healthcheck | null
  strategy: Strategie
  restart?: string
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
  desired_state: 'running' | 'stopped'
  created_at?: string
  updated_at?: string
  containers: Conteneur[] | null
  legacy_containers?: ConteneurOrigine[] | null
}
export interface Services { services: Service[]; docker_available: boolean }

export type GenreEcart = 'missing' | 'stopped' | 'unexpected_running' | 'outdated' | 'unhealthy' | 'duplicate' | 'orphan' | 'legacy_running'
export interface Ecart { kind: GenreEcart; service: string | null; container: string | null; message: string }
export interface Reconciliation { checked_at: string; services: number; managed_containers: number; ignored_containers: number; legacy_containers?: number; drifts: Ecart[] }

export interface Route { id: number; domain: string; path_prefix: string; service: string; port: number; target: string | null; websockets?: boolean; max_body_bytes?: number; connect_timeout_s?: number; read_timeout_s?: number; dns?: { managed: boolean; proxied: boolean } | null }

export interface ZoneDns { id: string; name: string }
export type SourceIp = 'config' | 'detected' | 'none'
export interface InfoDns { provider: string; configured: boolean; token_key: string; ip: { v4: string | null; v6: string | null; source: SourceIp }; zones: ZoneDns[]; error: string | null }
export interface EnregistrementDns { id: string; type: string; name: string; content: string; proxied: boolean | null; ttl: number; comment: string | null; managed: boolean; kind: 'domain' | 'acme' | null; services: string[] }
export interface EnregistrementsZone { zone: ZoneDns; records: EnregistrementDns[] }
export type ActionDns = 'create' | 'update' | 'delete' | 'unchanged'
export interface EtapePlanDns { action: ActionDns; type: 'A' | 'AAAA' | 'CNAME'; content: string; record_id: string | null; unmanaged: boolean }
export interface AvertissementDns { code: 'proxied_http01' | 'no_ip' | 'no_ipv6' | 'unmanaged' | (string & {}); message: string }
export interface PlanDns { domain: string; zone: ZoneDns | null; records: EnregistrementDns[]; managed: boolean; proxied: boolean | null; plan: EtapePlanDns[]; needs_confirm: boolean; warnings: AvertissementDns[]; certificate: 'http-01' | 'dns-01' }
export interface ApplicationDns { domain: string; result: 'created' | 'updated' | 'unchanged'; records: EnregistrementDns[]; warnings: AvertissementDns[] }
export interface ChoixDns { proxied: boolean; confirm: boolean }
export interface ResultatDns { result: 'created' | 'updated' | 'unchanged' | 'needs_confirm' | 'not_configured' | 'error'; message: string | null; warnings: AvertissementDns[] }
export interface DefinitionRoute { domain: string; path_prefix?: string; service: string; port: number; websockets?: boolean; dns?: ChoixDns }
export type RouteCreee = Omit<Route, 'dns'> & { dns?: ResultatDns | Route['dns'] }

export type Resultat = 'running' | 'succeeded' | 'failed' | 'cancelled'
export interface Deploiement {
  id: number
  kind?: 'deployment' | 'takeover'
  service: string
  image: string
  tag: string
  digest: string | null
  strategy: Strategie
  author: { sub: string; name: string }
  rollback_of: number | null
  started_at: string
  finished_at: string | null
  result: Resultat
  message: string | null
  switched: boolean
}
export type GenreEvenement = 'step' | 'health' | 'log' | 'result'
export interface Evenement { seq: number; at: string; kind: GenreEvenement; data: Record<string, unknown> }
export interface PageDeploiements { deployments: Deploiement[]; next: number | null }

export interface EntreeJournal { id: number; at: string; sub: string; name: string; action: string; target: string; details: unknown; result: 'ok' | 'failed'; message: string | null }
export interface Journal { entries: EntreeJournal[]; next: number | null }

export const COMMUN = 'commun'
export interface ResumePortee { scope: string; kind: 'common' | 'service'; service_exists: boolean; variables: number; secrets: number; inherited: number; draft_changes: number }
export interface Coffre { scopes: ResumePortee[]; draft: { changes: number; services: string[] } | null }
export interface EntreeCoffre { key: string; value: string | null; secret: boolean; injection: 'env' | 'file'; description: string; created_at?: string; updated_at?: string; rotated_at?: string | null; used_by?: string[]; inherited_by?: string[] }
export interface Heritee { key: string; from: string; available: boolean; overridden: boolean; secret: boolean; value: string | null; injection: 'env' | 'file' | null; description: string | null }
export interface Portee { scope: string; kind: 'common' | 'service'; service_exists: boolean; variables: number; secrets: number; entries: EntreeCoffre[]; inherited: Heritee[] }
export interface Revelation { scope: string; key: string; secret: boolean; value: string }
export interface ResultatRecherche { scope: string; kind: string; key: string; secret: boolean; value: string | null; matches: string[]; used_by: string[] }
export interface Recherche { results: ResultatRecherche[]; services: string[]; truncated: boolean }

export type Operation =
  | { op: 'set'; scope: string; key: string; value?: string; secret?: boolean; description?: string; injection?: 'env' | 'file' }
  | { op: 'delete' | 'inherit' | 'uninherit'; scope: string; key: string }
  | { op: 'rename'; scope: string; key: string; new_key: string }
  | { op: 'set_secret'; scope: string; key: string; secret: boolean }
export type GenreChangement = 'added' | 'modified' | 'deleted' | 'renamed' | 'inherited' | 'uninherited'
export interface Changement { key: string; change: GenreChangement; previous_key?: string; secret: boolean; was_secret?: boolean; fields?: string[]; value?: string; previous_value?: string }
export interface EcartPortee { scope: string; changes: Changement[] }
export interface Brouillon { operations: (Operation & { id: number; created_at: string; has_value?: boolean })[]; changes: number; scopes: EcartPortee[]; services: string[]; errors: { operation: number; message: string }[] }
export interface ResultatApplication { applied: number; scopes: EcartPortee[]; services: string[]; redeploy: { service: string; result: string; detail?: string; error?: string; message?: string }[] | null }

export type Decision = 'skip' | 'import' | 'inherit'
export type StatutApercu = 'new' | 'changed' | 'same' | 'to_decide'
export interface EntreeApercu { line: number; key: string; status: StatutApercu; secret: boolean; secret_detected?: string; value?: string; previous_value?: string; reason?: 'reference' | 'common_duplicate'; reference?: string; default_decision?: Decision; inherited: boolean; overrides_common: boolean }
export interface Apercu { scope: string; summary: Record<StatutApercu, number>; entries: EntreeApercu[]; errors: { line: number; message: string }[]; warnings: { line: number; message: string }[]; ignored_lines: number }
export interface Collage { scope: string; text: string; detect_secrets: boolean; decisions?: Record<string, Decision> }

export type GenreCible = 'postgres' | 'volumes' | 'etat'
export type GenreElement = 'postgres' | 'volume' | 'etat'
export type ResultatSauvegarde = 'running' | 'succeeded' | 'failed'
export type EtatVerification = 'unverified' | 'verified' | 'failed'
export interface Auteur { sub: string; name: string }
export interface DestinationSauvegarde { configured: boolean; endpoint: string | null; region: string | null; bucket: string | null; prefix: string | null; access_key_id: string | null; key_fingerprint: string | null; storage_size: number | null; storage_measured_at: string | null; updated_at: string | null }
export interface Retention { hourly: number; daily: number; weekly: number; monthly: number }
export interface ReferenceCoffre { scope: string; key: string }
export interface ParametresPostgres { host: string; port: number; network: string; image: string; user: string; password: ReferenceCoffre; databases: string[] }
export interface VolumeCible { name: string; pause: boolean }
export interface ElementExecution { name: string; kind: GenreElement; result: 'succeeded' | 'failed'; size: number | null; uploaded_size: number | null; new_chunks: number | null; reused_chunks: number | null; duration_ms: number; message: string | null }
export interface Execution { id: number; target_id: number | null; target: string; kind: GenreCible; trigger: 'manual' | 'scheduled'; author: Auteur | null; started_at: string; finished_at: string | null; result: ResultatSauvegarde; message: string | null; snapshot: string | null; total_size: number | null; uploaded_size: number | null; pruned_snapshots: number | null; freed_size: number | null; elements: ElementExecution[] }
export interface Instantane { id: string; target: string; date: string; total_size: number; uploaded_size: number; elements: { name: string; kind: GenreElement; size: number }[]; verification: EtatVerification; verified_at: string | null; verification_message: string | null }
export interface CibleSauvegarde { id: number; name: string; kind: GenreCible; enabled: boolean; schedule: string | null; retention: Retention; postgres: ParametresPostgres | null; volumes: VolumeCible[]; created_at: string; updated_at: string; next_run_at: string | null; last_run: Execution | null; last_snapshot: Instantane | null }
export interface SaisieCible { name?: string; kind?: GenreCible; enabled: boolean; schedule: string | null; retention: Retention; postgres?: ParametresPostgres; volumes?: VolumeCible[] }
export interface Restauration { id: number; target: string; snapshot: string; element: string; kind: GenreElement; mode: 'original' | 'copy'; destination: string; author: Auteur; started_at: string; finished_at: string | null; result: ResultatSauvegarde; message: string | null }
export type GenreActivite = 'run' | 'verify' | 'restore' | 'refresh' | 'configure'
export interface Activite { kind: GenreActivite; id: number | null; target: string | null; snapshot: string | null; started_at: string }
export interface ResumeSauvegardes { destination: DestinationSauvegarde; total_size: number | null; snapshots: number; targets: CibleSauvegarde[]; activity: Activite | null; verify_schedule: string; next_verify_at: string | null }
export interface SaisieDestination { endpoint: string; region: string; bucket: string; prefix: string; access_key_id: string; secret_access_key?: string; backup_key?: string }
export interface ResultatDestination { destination: DestinationSauvegarde; repository: 'created' | 'existing'; imported_key: boolean; snapshots: number }
export interface DemandeRestauration { element: string; mode: 'original' | 'copy'; copy_name?: string; confirm: true; confirm_name: string }
export interface Registre { host: string; organization: string; username: string; updated_at: string; updated_by: string; checked_at: string }
export interface ImageRegistre { name: string; image: string; updated_at: string; services: string[] }
export interface TagImage { tag: string; digest: string; created_at: string; deployed: boolean }
export interface TagsService { image: string; tags: TagImage[] }
export interface Nettoyage { keep: number; dry_run: boolean; removed: { id: string; service: string; references: string[] }[]; kept: number; errors: { id: string; message: string }[] }

export function permissionsQuai(d: QuaiDroits | null | undefined) {
  return {
    visible: !!d?.read,
    piloter: !!d?.read && !!d.operate,
    administrer: !!d?.read && !!d.admin,
  }
}

export type DroitsQuai = ReturnType<typeof permissionsQuai>

export const nomPortee = (scope: string) => (scope === COMMUN ? 'Communs' : scope)
export const nomStrategie = (s: Strategie) => (s === 'bleu-vert' ? 'Bleu-vert' : 'Recréation')
const pluriel = (n: number, un: string, plusieurs = `${un}s`) => `${n} ${n > 1 ? plusieurs : un}`

const ECARTS: Record<GenreEcart, { label: string; tone: Tone; rang: number }> = {
  unhealthy: { label: 'Santé en échec', tone: 'dgr', rang: 0 },
  missing: { label: 'Sans conteneur', tone: 'dgr', rang: 1 },
  stopped: { label: 'Arrêté', tone: 'dgr', rang: 2 },
  unexpected_running: { label: 'Tourne, arrêt voulu', tone: 'att', rang: 3 },
  duplicate: { label: 'Plusieurs conteneurs', tone: 'att', rang: 4 },
  outdated: { label: 'Pas à jour', tone: 'att', rang: 5 },
  orphan: { label: 'Orphelin', tone: 'att', rang: 6 },
  legacy_running: { label: 'Servi par Dokploy', tone: 'info', rang: 7 },
}
export const ecartInfo = (e: Ecart) => ECARTS[e.kind] ?? { label: e.kind, tone: 'att' as Tone, rang: 9 }

export function etatService(s: Service, ecarts: Ecart[]): { label: string; tone: Tone } {
  if (s.containers === null) return { label: 'Inconnu', tone: '' }
  const pire = ecarts.filter((e) => e.service === s.name).toSorted((a, b) => ecartInfo(a).rang - ecartInfo(b).rang)[0]
  const actifs = s.containers.filter((c) => c.state === 'running')
  if (pire?.kind === 'legacy_running' && actifs.length) return { label: 'Dokploy tourne aussi', tone: 'att' }
  if (pire) return { label: ecartInfo(pire).label, tone: ecartInfo(pire).tone }
  if (s.desired_state === 'stopped' || !actifs.length) return { label: 'Arrêté', tone: '' }
  if (actifs.some((c) => c.health === 'starting')) return { label: 'Démarrage', tone: 'att' }
  if (actifs.some((c) => c.health === 'unhealthy')) return { label: 'Santé en échec', tone: 'dgr' }
  return { label: actifs.some((c) => c.health === 'healthy') ? 'En bonne santé' : 'En marche', tone: 'ok' }
}

export function resumeServeur(liste: Services | null, recon: Reconciliation | null): { titre: string; detail: string; tone: Tone } {
  if (!liste) return { titre: '', detail: '', tone: '' }
  if (!liste.docker_available) return { titre: 'Docker injoignable.', detail: 'L’état des conteneurs n’a pas pu être lu.', tone: 'dgr' }
  const tous = recon?.drifts ?? []
  const ecarts = tous.filter((e) => ecartInfo(e).tone !== 'info')
  const total = liste.services.length
  const etats = liste.services.map((s) => etatService(s, tous))
  const sains = etats.filter((e) => e.tone === 'ok').length
  const dokploy = etats.filter((e) => e.tone === 'info').length
  const detail = [`${sains} ${sains > 1 ? 'services' : 'service'} sur ${total} en bonne santé`, dokploy ? `${dokploy} ${dokploy > 1 ? 'servis' : 'servi'} par Dokploy` : '', ecarts.length ? `${pluriel(ecarts.length, 'écart')} en cours` : 'aucun écart'].filter(Boolean).join(' · ')
  if (!total) return { titre: 'Aucun service.', detail: 'Aucun service n’est encore déclaré dans Quai.', tone: '' }
  if (!ecarts.length && sains + dokploy === total) return { titre: 'Tout tourne.', detail, tone: 'ok' }
  const dgr = ecarts.some((e) => ecartInfo(e).tone === 'dgr')
  return { titre: ecarts.length ? `${pluriel(ecarts.length, 'point')} à traiter.` : 'Presque tout tourne.', detail, tone: dgr ? 'dgr' : 'att' }
}

export function domainesParService(routes: Route[]): Map<string, string[]> {
  const m = new Map<string, string[]>()
  for (const r of routes) m.set(r.service, [...(m.get(r.service) ?? []), r.domain + r.path_prefix])
  return m
}

export function filtrerServices(services: Service[], domaines: Map<string, string[]>, requete: string): Service[] {
  const mots = requete.toLocaleLowerCase('fr').split(/\s+/).filter(Boolean)
  if (!mots.length) return services
  return services.filter((s) => {
    const texte = [s.name, s.image, s.tag, ...(domaines.get(s.name) ?? [])].join(' ').toLocaleLowerCase('fr')
    return mots.every((m) => texte.includes(m))
  })
}

export const heure = (iso: string, secondes = false) => new Date(iso).toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit', ...(secondes ? { second: '2-digit' } : {}) })
export const dateHeure = (iso: string) => new Date(iso).toLocaleString('fr-FR', { dateStyle: 'medium', timeStyle: 'short' })

export function duree(debut: string, fin: string | null, maintenant: Date = new Date()): string {
  const ms = (fin ? new Date(fin) : maintenant).getTime() - new Date(debut).getTime()
  if (!Number.isFinite(ms) || ms < 0) return ''
  const s = Math.round(ms / 1000)
  if (s < 60) return `${s} s`
  const m = Math.floor(s / 60)
  if (m < 60) return `${m} min ${String(s % 60).padStart(2, '0')} s`
  return `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, '0')}`
}

const RESULTATS: Record<Resultat, { label: string; tone: Tone }> = {
  running: { label: 'En cours', tone: 'att' },
  succeeded: { label: 'Réussi', tone: 'ok' },
  failed: { label: 'En échec', tone: 'dgr' },
  cancelled: { label: 'Annulé', tone: '' },
}
export const resultatInfo = (r: Resultat) => RESULTATS[r] ?? { label: r, tone: '' as Tone }

export function versionPrecedente(historique: Deploiement[], d: Deploiement): string | null {
  return historique.filter((h) => h.id < d.id && h.result === 'succeeded').toSorted((a, b) => b.id - a.id)[0]?.tag ?? null
}

export function detailHistorique(d: Deploiement): string {
  const auteur = d.author.name || d.author.sub
  if (d.result === 'failed') return [dateHeure(d.started_at), d.message || 'en échec', d.switched ? '' : 'ancienne version gardée'].filter(Boolean).join(' · ')
  if (d.result === 'cancelled') return `${dateHeure(d.started_at)} · annulé par ${auteur}`
  if (d.result === 'running') return `en cours · ${auteur}`
  return [dateHeure(d.started_at), auteur, duree(d.started_at, d.finished_at), d.rollback_of ? 'retour arrière' : ''].filter(Boolean).join(' · ')
}

export const nomDeploiement = (d: Deploiement) => (d.kind === 'takeover' ? 'Reprise' : d.rollback_of ? 'Retour arrière' : 'Déploiement')
export const origineEnMarche = (s: Service) => !!s.legacy_containers?.some((c) => c.state === 'running')
export const servieParDokploy = (s: Service) => origineEnMarche(s) && !s.containers?.some((c) => c.state === 'running')

export const peutAnnuler = (d: Deploiement) => d.result === 'running' && !d.switched
export const peutRevenir = (d: Deploiement, enPlace: number | null) => d.result === 'succeeded' && d.id !== enPlace
export const enPlace = (historique: Deploiement[]) => historique.filter((d) => d.result === 'succeeded').toSorted((a, b) => b.id - a.id)[0]?.id ?? null

export type StatutEtape = 'attente' | 'cours' | 'fait' | 'echec' | 'saute'
export interface Etape { id: string; n: number; nom: string; detail: string; statut: StatutEtape }
const ORDRE: Record<Strategie, string[]> = {
  'bleu-vert': ['pull', 'create', 'health', 'switch', 'drain', 'stop_old'],
  recreation: ['pull', 'stop_old', 'create', 'health'],
}
const ORDRE_REPRISE: Record<Strategie, string[]> = {
  'bleu-vert': ['pull', 'create', 'health', 'switch', 'stop_origin'],
  recreation: ['pull', 'stop_origin', 'create', 'health', 'switch'],
}
const NOMS_ETAPES: Record<string, string> = { pull: 'Image', create: 'Démarrage', health: 'Santé', switch: 'Bascule', drain: 'Drainage', stop_old: 'Ancienne version', stop_origin: 'Conteneur Dokploy', cleanup: 'Nettoyage', restore: 'Restauration' }
const STATUTS: Record<string, StatutEtape> = { started: 'cours', done: 'fait', failed: 'echec', skipped: 'saute' }

function detailParDefaut(id: string, strategie: Strategie, drainage: number | undefined, reprise: boolean): string {
  switch (id) {
    case 'pull': return 'Pull par digest'
    case 'create': return strategie === 'bleu-vert' ? (reprise ? 'À côté de Dokploy' : 'À côté de l’ancienne') : 'Nouveau conteneur'
    case 'health': return 'Contrôles de santé'
    case 'switch': return 'Bascule du proxy'
    case 'drain': return `Ancienne, ${drainage ?? 30} s max`
    case 'stop_old': return strategie === 'bleu-vert' ? 'Arrêt et suppression' : 'Arrêt propre'
    case 'stop_origin': return 'Arrêté, gardé'
    default: return ''
  }
}

export function etapes(d: Deploiement, evenements: Evenement[], drainage?: number): Etape[] {
  const ordre = d.kind === 'takeover' ? ORDRE_REPRISE : ORDRE
  const ids = [...ordre[d.strategy] ?? ordre.recreation]
  for (const e of evenements) {
    const id = e.kind === 'step' ? String(e.data.step ?? '') : ''
    if (id && !ids.includes(id)) ids.push(id)
  }
  const essais = evenements.filter((e) => e.kind === 'health')
  const reussis = essais.filter((e) => e.data.ok === true).length
  return ids.map((id, i) => {
    const derniers = evenements.filter((e) => e.kind === 'step' && e.data.step === id)
    const dernier = derniers.at(-1)
    const statut = dernier ? (STATUTS[String(dernier.data.status)] ?? 'cours') : 'attente'
    let detail = detailParDefaut(id, d.strategy, drainage, d.kind === 'takeover')
    if (id === 'health' && essais.length) detail = `${pluriel(essais.length, 'contrôle')}, ${reussis} ${reussis > 1 ? 'réussis' : 'réussi'}`
    else if (dernier && statut !== 'cours' && typeof dernier.data.message === 'string' && dernier.data.message) detail = dernier.data.message
    return { id, n: i + 1, nom: NOMS_ETAPES[id] ?? id, detail, statut }
  })
}

export interface LigneJournal { seq: number; heure: string; texte: string; tone: Tone }
export function lignesJournal(evenements: Evenement[]): LigneJournal[] {
  return evenements.map((e) => {
    const d = e.data
    const texte = (() => {
      switch (e.kind) {
        case 'step': return `${NOMS_ETAPES[String(d.step)] ?? String(d.step)} · ${String(d.message ?? d.status ?? '')}`
        case 'health': return `santé${typeof d.attempt === 'number' ? ` (essai ${d.attempt})` : ''} · ${d.ok ? 'OK' : 'en échec'}${d.message ? ` · ${String(d.message)}` : ''}`
        case 'log': return String(d.line ?? '')
        case 'result': return `${resultatInfo(String(d.result) as Resultat).label}${d.message ? ` · ${String(d.message)}` : ''}`
        default: return JSON.stringify(d)
      }
    })()
    const tone: Tone = (e.kind === 'step' && d.status === 'failed') || (e.kind === 'result' && d.result === 'failed') ? 'dgr' : e.kind === 'health' && !d.ok ? 'att' : e.kind === 'result' && d.result === 'succeeded' ? 'ok' : ''
    return { seq: e.seq, heure: heure(e.at, true), texte, tone }
  })
}

export interface MessageSse { event: string; data: string; id?: string }
export function decouperSse(tampon: string): { messages: MessageSse[]; reste: string } {
  const blocs = tampon.replace(/\r\n?/g, '\n').split('\n\n')
  const reste = blocs.pop() ?? ''
  const messages: MessageSse[] = []
  for (const bloc of blocs) {
    const m: MessageSse = { event: 'message', data: '' }
    const donnees: string[] = []
    for (const ligne of bloc.split('\n')) {
      if (!ligne || ligne.startsWith(':')) continue
      const i = ligne.indexOf(':')
      const champ = i < 0 ? ligne : ligne.slice(0, i)
      const valeur = i < 0 ? '' : ligne.slice(i + 1).replace(/^ /, '')
      if (champ === 'event') m.event = valeur
      else if (champ === 'data') donnees.push(valeur)
      else if (champ === 'id') m.id = valeur
    }
    if (!donnees.length) continue
    m.data = donnees.join('\n')
    messages.push(m)
  }
  return { messages, reste }
}

export type EtatLigne = '' | 'nouveau' | 'modifie' | 'supprime' | 'renomme'
export interface Ligne {
  id: string
  cle: string
  valeur: string
  valeurConnue: boolean
  secret: boolean
  etat: EtatLigne
  herite: boolean
  injection: 'env' | 'file'
}

export function lignesDeLaPortee(p: Portee, changements: Changement[]): Ligne[] {
  const lignes: Ligne[] = p.entries.map((e) => ({ id: `k:${e.key}`, cle: e.key, valeur: e.value ?? '', valeurConnue: e.value !== null, secret: e.secret, etat: '', herite: false, injection: e.injection }))
  const heritees: Ligne[] = p.inherited.filter((h) => !h.overridden).map((h) => ({ id: `h:${h.key}`, cle: h.key, valeur: h.value ?? '', valeurConnue: h.value !== null, secret: h.secret, etat: '', herite: true, injection: h.injection ?? 'env' }))
  for (const c of changements) {
    const propre = lignes.find((l) => l.cle === (c.change === 'renamed' ? c.previous_key : c.key))
    switch (c.change) {
      case 'added':
        if (propre) Object.assign(propre, { secret: c.secret, etat: 'modifie' as EtatLigne, ...(c.value !== undefined ? { valeur: c.value, valeurConnue: true } : { valeur: '', valeurConnue: false }) })
        else lignes.push({ id: `k:${c.key}`, cle: c.key, valeur: c.value ?? '', valeurConnue: c.value !== undefined, secret: c.secret, etat: 'nouveau', herite: false, injection: 'env' })
        break
      case 'modified':
        if (!propre) break
        propre.secret = c.secret
        propre.etat = 'modifie'
        if (c.value !== undefined) { propre.valeur = c.value; propre.valeurConnue = true } else if (c.fields?.includes('value') || c.secret) { propre.valeur = ''; propre.valeurConnue = false }
        break
      case 'deleted':
        if (propre) propre.etat = 'supprime'
        break
      case 'renamed':
        if (!propre) break
        propre.cle = c.key
        propre.id = `k:${c.key}`
        propre.secret = c.secret
        propre.etat = 'renomme'
        if (c.value !== undefined) { propre.valeur = c.value; propre.valeurConnue = true } else if (c.secret) { propre.valeur = ''; propre.valeurConnue = false }
        break
      case 'inherited': {
        const h = heritees.find((x) => x.cle === c.key)
        if (h) h.etat = 'nouveau'
        else heritees.push({ id: `h:${c.key}`, cle: c.key, valeur: c.value ?? '', valeurConnue: c.value !== undefined, secret: c.secret, etat: 'nouveau', herite: true, injection: 'env' })
        break
      }
      case 'uninherited': {
        const h = heritees.find((x) => x.cle === c.key)
        if (h) h.etat = 'supprime'
        break
      }
    }
  }
  return [...lignes, ...heritees]
}

export interface Saisie { cle: string; valeur: string; secret: boolean; valeurSaisie: boolean }
export const CLE_VALIDE = /^[A-Za-z_][A-Za-z0-9_]*$/

export function operationsDeLigne(scope: string, avant: Ligne | null, apres: Saisie): Operation[] {
  const cle = apres.cle.trim()
  if (!cle || !CLE_VALIDE.test(cle)) return []
  if (!avant) return [{ op: 'set', scope, key: cle, value: apres.valeur, secret: apres.secret }]
  if (avant.herite || avant.etat === 'supprime') return []
  const ops: Operation[] = []
  if (cle !== avant.cle) ops.push({ op: 'rename', scope, key: avant.cle, new_key: cle })
  const valeurChangee = apres.valeurSaisie && (apres.secret || avant.secret ? apres.valeur !== '' && (!avant.valeurConnue || apres.valeur !== avant.valeur) : apres.valeur !== avant.valeur)
  if (valeurChangee) ops.push({ op: 'set', scope, key: cle, value: apres.valeur })
  if (apres.secret !== avant.secret) ops.push({ op: 'set_secret', scope, key: cle, secret: apres.secret })
  return ops
}

export function operationRetrait(scope: string, l: Ligne): Operation | null {
  if (l.etat === 'supprime') return null
  return l.herite ? { op: 'uninherit', scope, key: l.cle } : { op: 'delete', scope, key: l.cle }
}

export function heritagesDuService(p: Portee, changements: Changement[]): Set<string> {
  const h = new Set(p.inherited.map((x) => x.key))
  for (const c of changements) {
    if (c.change === 'inherited') h.add(c.key)
    else if (c.change === 'uninherited') h.delete(c.key)
  }
  return h
}

export interface CleHeritable { cle: string; valeur: string; secret: boolean; surchargee: boolean }
export function clesHeritables(commun: Ligne[], herites: Set<string>, service: Ligne[]): CleHeritable[] {
  const propres = new Set(service.filter((l) => !l.herite && l.etat !== 'supprime').map((l) => l.cle))
  return commun
    .filter((l) => !l.herite && l.etat !== 'supprime' && !herites.has(l.cle))
    .map((l) => ({ cle: l.cle, valeur: l.secret ? '' : l.valeur, secret: l.secret, surchargee: propres.has(l.cle) }))
    .sort((a, b) => a.cle.localeCompare(b.cle))
}

export function heritiersDeLaCle(cle: string, entree: EntreeCoffre | undefined, b: Brouillon | null): Set<string> {
  const h = new Set(entree?.inherited_by ?? [])
  for (const p of b?.scopes ?? []) {
    if (p.scope === COMMUN) continue
    for (const c of p.changes) {
      if (c.key !== cle) continue
      if (c.change === 'inherited') h.add(p.scope)
      else if (c.change === 'uninherited') h.delete(p.scope)
    }
  }
  return h
}

export function operationsHeritage(cle: string, avant: Set<string>, apres: Set<string>): Operation[] {
  return [
    ...[...apres].filter((s) => !avant.has(s)).sort().map((scope): Operation => ({ op: 'inherit', scope, key: cle })),
    ...[...avant].filter((s) => !apres.has(s)).sort().map((scope): Operation => ({ op: 'uninherit', scope, key: cle })),
  ]
}

export const peutReveler = (l: Ligne, administrer: boolean) => administrer && l.secret && !l.herite && l.etat === ''

export function resumeBrouillon(b: Brouillon | null): { texte: string; portees: string } {
  if (!b?.changes) return { texte: '', portees: '' }
  const portees = b.scopes.filter((p) => p.changes.length)
  return {
    texte: `${pluriel(b.changes, 'changement')} dans ${pluriel(portees.length, 'portée')}`,
    portees: portees.map((p) => `${nomPortee(p.scope)} (${p.changes.length})`).join(', '),
  }
}

const CHANGEMENTS: Record<GenreChangement, { label: string; tone: Tone }> = {
  added: { label: 'Nouveau', tone: 'ok' },
  modified: { label: 'Modifié', tone: 'info' },
  deleted: { label: 'Supprimé', tone: 'dgr' },
  renamed: { label: 'Renommé', tone: 'info' },
  inherited: { label: 'Hérité', tone: '' },
  uninherited: { label: 'Plus hérité', tone: 'att' },
}
export const changementInfo = (c: Changement) => CHANGEMENTS[c.change] ?? { label: c.change, tone: '' as Tone }

export function detailChangement(c: Changement): string {
  if (c.change === 'renamed') return `${c.previous_key} → ${c.key}`
  if (c.change === 'inherited' || c.change === 'uninherited') return 'clé commune'
  if (c.change === 'deleted') return c.secret ? 'secret' : (c.previous_value ?? c.value ?? '')
  const morceaux: string[] = []
  if (c.value !== undefined) morceaux.push(c.previous_value !== undefined ? `${c.previous_value} → ${c.value}` : c.value)
  else if (c.change === 'added' || c.fields?.includes('value')) morceaux.push(c.secret ? 'valeur secrète' : 'valeur')
  if (c.fields?.includes('secret')) morceaux.push(c.secret ? 'devient secret' : 'n’est plus secret')
  return morceaux.join(' · ')
}

const STATUTS_APERCU: Record<StatutApercu, { label: string; tone: Tone }> = {
  new: { label: 'Nouveau', tone: 'ok' },
  changed: { label: 'Modifié', tone: 'info' },
  same: { label: 'Identique', tone: '' },
  to_decide: { label: 'À trancher', tone: 'att' },
}
export const statutApercu = (e: EntreeApercu) => STATUTS_APERCU[e.status] ?? { label: e.status, tone: '' as Tone }

export function detailApercu(e: EntreeApercu): string {
  switch (e.status) {
    case 'new': return e.secret ? (e.secret_detected ? `Secret détecté (${e.secret_detected})` : 'Secret') : 'Variable'
    case 'changed': return e.secret ? 'Valeur secrète remplacée' : `${e.previous_value ?? ''} → ${e.value ?? ''}`
    case 'same': return e.inherited ? 'Déjà dans Communs, ignoré' : 'Déjà identique, ignoré'
    case 'to_decide': return e.reason === 'reference' ? 'Référence Vault : ignorée sauf choix contraire, saisir la valeur dans Lignes' : 'Même valeur que la clé commune : hériter plutôt que copier ?'
    default: return ''
  }
}

export function choixApercu(e: EntreeApercu): { value: Decision; label: string }[] {
  if (e.status !== 'to_decide') return []
  if (e.reason === 'reference') return [{ value: 'skip', label: 'Ignorer' }, { value: 'import', label: 'Copier le texte tel quel' }]
  return [{ value: 'inherit', label: 'Hériter de Communs' }, { value: 'import', label: 'Copier la valeur' }, { value: 'skip', label: 'Ignorer' }]
}

export const decisionParDefaut = (e: EntreeApercu): Decision => e.default_decision ?? (e.reason === 'reference' ? 'skip' : e.reason === 'common_duplicate' ? 'inherit' : 'import')

export function aImporter(a: Apercu | null, decisions: Record<string, Decision>): number {
  if (!a) return 0
  return a.entries.filter((e) => e.status === 'new' || e.status === 'changed' || (e.status === 'to_decide' && (decisions[e.key] ?? decisionParDefaut(e)) !== 'skip')).length
}

export const ORGANISATION_DEFAUT = 'Plblsfr'
export const ORGANISATION_VALIDE = /^[A-Za-z0-9-]{1,39}$/
export const digestCourt = (d: string | null | undefined) => (d ?? '').replace(/^sha256:/, '').slice(0, 12)

export function raisonRegistre(e: unknown, defaut: string): string {
  const code = typeof e === 'object' && e !== null && 'code' in e ? String((e as { code: unknown }).code) : ''
  switch (code) {
    case 'registry_not_configured': return 'Aucun registre connecté'
    case 'not_registry_image': return 'L’image n’est pas sur le registre connecté'
    case 'github_unavailable': return 'GitHub est injoignable'
    case 'registry_refused': return 'GitHub refuse le jeton du registre'
    default: return defaut
  }
}

export const raisonRepliTags = (e: unknown) => `${raisonRegistre(e, 'La liste des tags est indisponible')} : saisir le tag.`

export function corpsConnexion(jeton: string, organisation: string): { token: string; organization?: string } {
  const org = organisation.trim()
  return org ? { token: jeton.trim(), organization: org } : { token: jeton.trim() }
}

export function corpsNettoyage(garder: number | null, essai: boolean): { keep?: number; dry_run: boolean } {
  return garder === null ? { dry_run: essai } : { keep: garder, dry_run: essai }
}

export const servicesAssociables = (img: ImageRegistre, services: string[]) => services.filter((s) => !img.services.includes(s))

const ACTIONS: Record<string, string> = {
  'service.create': 'Service déclaré', 'service.update': 'Service modifié', 'service.delete': 'Service supprimé', 'service.start': 'Démarrage', 'service.stop': 'Arrêt',
  'service.restart': 'Redémarrage', 'service.recreate': 'Recréation', 'volume.create': 'Volume créé', 'volume.delete': 'Volume supprimé', 'network.create': 'Réseau créé',
  'vault.draft.add': 'Brouillon complété', 'vault.draft.discard': 'Brouillon abandonné', 'vault.import': 'Import .env', 'vault.apply': 'Brouillon appliqué', 'vault.reveal': 'Secret lu',
  'route.create': 'Route créée', 'route.update': 'Route modifiée', 'route.delete': 'Route supprimée', 'deployment.create': 'Déploiement', 'deployment.rollback': 'Retour arrière', 'deployment.cancel': 'Déploiement annulé',
  'service.takeover': 'Reprise', 'service.handback': 'Rendu à Dokploy', 'service.release_origin': 'Conteneur Dokploy supprimé', 'volume.adopt': 'Volume adopté', 'volume.release': 'Volume libéré',
  'network.adopt': 'Réseau adopté', 'import.compose': 'Import Compose',
  'backup.destination.update': 'Destination des backups', 'backup.key.reveal': 'Clé de backup lue', 'backup.target.create': 'Cible de backup créée', 'backup.target.update': 'Cible de backup modifiée',
  'backup.target.delete': 'Cible de backup supprimée', 'backup.run': 'Backup lancé', 'backup.refresh': 'Index des instantanés relu', 'backup.verify': 'Vérification d’un instantané', 'backup.restore': 'Restauration',
  'logs.retention': 'Rétention des logs', 'probe.create': 'Sonde créée', 'probe.update': 'Sonde modifiée', 'probe.delete': 'Sonde supprimée', 'probe.from_routes': 'Sondes créées depuis les routes',
  'registry.update': 'Registre connecté', 'registry.delete': 'Registre déconnecté', 'service.image': 'Image changée', 'images.prune': 'Images nettoyées',
  'alert.ack': 'Alerte accusée', 'alert.rule.create': 'Règle d’alerte créée', 'alert.rule.update': 'Règle d’alerte modifiée', 'alert.rule.delete': 'Règle d’alerte supprimée',
  'alert.channel.create': 'Canal d’alerte créé', 'alert.channel.update': 'Canal d’alerte modifié', 'alert.channel.delete': 'Canal d’alerte supprimé', 'alert.channel.test': 'Canal d’alerte testé',
  'alert.silence.create': 'Mise en silence', 'alert.silence.delete': 'Silence levé', 'alert.update.check': 'Mise à jour de Quai vérifiée',
}
export const nomAction = (a: string) => ACTIONS[a] ?? a

export type StatutServiceImport = 'new' | 'same' | 'different' | 'error'
export type ChoixService = 'create' | 'update' | 'skip'
export interface EcartChamp { field: string; current: unknown; proposed: unknown }
export interface ServiceImport {
  name: string
  compose_service: string
  status: StatutServiceImport
  errors: string[]
  default_decision: ChoixService
  differences: EcartChamp[]
  definition: Partial<Service> | null
  env_file: boolean
  container: { id: string; name: string; state: string; image: string } | null
  variables: { own: string[]; inherited: string[]; receives: string[] }
  desired_state: 'running' | 'stopped'
}
export type StatutRouteImport = 'new' | 'same' | 'conflict'
export interface RouteImport { domain: string; path_prefix: string; service: string; port: number; source: string; router: string; status: StatutRouteImport; existing?: { id: number; service: string; port: number } }
export interface RessourceImport { name: string; docker_name: string; external: boolean; internal?: boolean; services: string[]; exists: boolean | null }
export type StatutVariableImport = 'new' | 'changed' | 'same' | 'to_decide' | 'ignored'
export type RaisonVariableImport = 'reference' | 'missing_value' | 'unknown' | 'compose_only' | 'in_image' | 'inherit'
export interface VariableImport {
  key: string
  scope?: string
  readers: string[]
  secret: boolean
  secret_detected?: string
  source: 'env' | 'containers' | 'none'
  status: StatutVariableImport
  reason?: RaisonVariableImport
  notes?: string[]
  value?: string
  differs?: boolean
  candidates?: string[]
  inherit?: string[]
  default_decision: string
}
export interface RemarqueImport { service?: string; field?: string; message: string }
export interface ApercuImport {
  project: string
  prefix: string
  docker_available: boolean
  summary: { services: Record<string, number>; routes: Record<string, number>; variables: Record<string, number> }
  services: ServiceImport[]
  routes: RouteImport[]
  networks: RessourceImport[]
  volumes: RessourceImport[]
  variables: VariableImport[]
  warnings: RemarqueImport[]
  notes: RemarqueImport[]
  env: { errors: { line: number; message: string }[]; warnings: { line: number; message: string }[]; ignored_lines: number }
}
export interface DecisionsImport { services: Record<string, ChoixService>; variables: Record<string, string> }
export interface DemandeImport { compose: string; project?: string; env?: string; from_containers: boolean; prefix: string; decisions?: DecisionsImport }
export interface ResultatImport {
  project: string
  services: { created: string[]; updated: string[]; skipped: string[] }
  routes: { created: { id: number; domain: string; path_prefix: string; service: string; port: number }[]; conflicts: { domain: string; path_prefix: string; service: string }[] }
  variables: { operations: number; keys: { key: string; scope: string }[]; skipped: { key: string; reason: string }[] }
  adopted: { networks: string[]; volumes: string[] }
  draft: Brouillon
  proxy_reloaded: boolean | null
}

export interface ComposeTransmis { compose: string; env: string; projet: string }
let composeEnAttente: ComposeTransmis | null = null
export function transmettreCompose(c: ComposeTransmis) { composeEnAttente = c }
export function reprendreCompose(): ComposeTransmis | null {
  const c = composeEnAttente
  composeEnAttente = null
  return c
}

export interface DumpInit { filename: string; format: 'sql' | 'gzip'; size: number; sha256: string; uploaded_at: string; uploaded_by: string; mounted_at: string; script: string }
export const imagePostgres = (image: string) => /(^|\/)(postgres(ql)?|postgis)$/.test(image.trim().toLowerCase())
export const fichierDumpAccepte = (nom: string) => /\.(sql|sql\.gz|gz)$/i.test(nom)

export interface SaisieImport { compose: string; projet: string; prefixe: string; env: string; conteneurs: boolean }
export function demandeImport(f: SaisieImport): DemandeImport {
  const env = f.env.trim() ? f.env : undefined
  return { compose: f.compose, project: f.projet.trim() || undefined, ...(env !== undefined ? { env } : {}), from_containers: f.conteneurs, prefix: f.prefixe.trim() }
}

const STATUTS_SERVICE_IMPORT: Record<StatutServiceImport, { label: string; tone: Tone }> = {
  new: { label: 'Nouveau', tone: 'ok' },
  same: { label: 'Identique', tone: '' },
  different: { label: 'Différent', tone: 'info' },
  error: { label: 'En erreur', tone: 'dgr' },
}
export const statutServiceImport = (s: ServiceImport) => STATUTS_SERVICE_IMPORT[s.status] ?? { label: s.status, tone: '' as Tone }

export function choixServiceImport(s: ServiceImport): { value: ChoixService; label: string }[] {
  switch (s.status) {
    case 'new': return [{ value: 'create', label: 'Créer' }, { value: 'skip', label: 'Ignorer' }]
    case 'different': return [{ value: 'skip', label: 'Garder l’existant' }, { value: 'update', label: 'Remplacer la définition' }]
    case 'same': return [{ value: 'skip', label: 'Rien à faire' }]
    default: return [{ value: 'skip', label: 'Ignorer' }]
  }
}

const STATUTS_ROUTE_IMPORT: Record<StatutRouteImport, { label: string; tone: Tone }> = {
  new: { label: 'Nouvelle', tone: 'ok' },
  same: { label: 'Identique', tone: '' },
  conflict: { label: 'Conflit', tone: 'att' },
}
export const statutRouteImport = (r: RouteImport) => STATUTS_ROUTE_IMPORT[r.status] ?? { label: r.status, tone: '' as Tone }

export function etatRessourceImport(r: RessourceImport): { label: string; tone: Tone } {
  if (r.exists === null) return { label: 'Docker injoignable', tone: '' }
  if (r.exists) return { label: 'Existant, adopté', tone: 'info' }
  return { label: r.external ? 'Externe absent' : 'À créer au démarrage', tone: r.external ? 'att' : '' }
}

const STATUTS_VARIABLE_IMPORT: Record<StatutVariableImport, { label: string; tone: Tone }> = {
  new: { label: 'Nouvelle', tone: 'ok' },
  changed: { label: 'Modifiée', tone: 'info' },
  same: { label: 'Identique', tone: '' },
  to_decide: { label: 'À trancher', tone: 'att' },
  ignored: { label: 'Ignorée', tone: '' },
}
export const statutVariableImport = (v: VariableImport) => STATUTS_VARIABLE_IMPORT[v.status] ?? { label: v.status, tone: '' as Tone }

export function raisonVariableImport(v: VariableImport): string {
  switch (v.reason) {
    case 'reference': return 'Référence Vault non résolue : valeur à saisir dans le coffre'
    case 'missing_value': return 'Aucune valeur, ni dans le .env ni dans les conteneurs : à saisir dans le coffre'
    case 'unknown': return v.candidates?.length ? `Aucun service connu ne la lit ; candidats : ${v.candidates.join(', ')}` : 'Aucun service connu ne la lit'
    case 'compose_only': return 'Ne sert qu’au compose (tag, chemin…)'
    case 'in_image': return 'Même valeur que plbls.env, déjà dans les images'
    case 'inherit': return `Valeur commune déjà là, héritage à ajouter pour ${(v.inherit ?? []).join(', ')}`
    default: return ''
  }
}

export function valeurVariableImport(v: VariableImport): string {
  const source = v.source === 'env' ? 'du .env' : v.source === 'containers' ? 'des conteneurs' : ''
  const valeur = v.secret ? 'valeur secrète' : v.value !== undefined ? v.value : ''
  return [valeur, valeur && source ? source : '', v.differs ? 'diffère du conteneur' : ''].filter(Boolean).join(' · ')
}

export const aUneValeur = (v: VariableImport) => v.reason !== 'missing_value' && v.reason !== 'reference'

export function porteesImport(a: ApercuImport, existants: string[], services: Record<string, ChoixService>): string[] {
  const crees = a.services.filter((s) => (services[s.name] ?? s.default_decision) !== 'skip').map((s) => s.name)
  return [COMMUN, ...new Set([...existants, ...crees].toSorted((x, y) => x.localeCompare(y, 'fr')))]
}

export function decisionVariable(v: VariableImport, choix: Record<string, string>, portees: string[]): string {
  const c = choix[v.key]
  if (c !== undefined) return c
  return v.default_decision === 'skip' || portees.includes(v.default_decision) ? v.default_decision : 'skip'
}

export function choixVariableImport(v: VariableImport, portees: string[]): { value: string; label: string }[] {
  const ignorer = { value: 'skip', label: 'Ignorer' }
  if (!aUneValeur(v)) return [ignorer]
  const proposees = v.scope && portees.includes(v.scope) ? [v.scope, ...portees.filter((p) => p !== v.scope)] : portees
  return [...proposees.map((p) => ({ value: p, label: `${nomPortee(p)}${p === v.scope ? ' (proposée)' : ''}` })), ignorer]
}

export interface GroupeVariables { id: string; titre: string; variables: VariableImport[] }
export function groupesVariables(variables: VariableImport[]): GroupeVariables[] {
  const m = new Map<string, VariableImport[]>()
  for (const v of variables) {
    const id = v.status === 'ignored' ? '~ignorees' : (v.scope ?? '~sans')
    m.set(id, [...(m.get(id) ?? []), v])
  }
  const rang = (id: string) => (id === COMMUN ? 0 : id === '~sans' ? 2 : id === '~ignorees' ? 3 : 1)
  const titre = (id: string) => (id === '~sans' ? 'Sans portée proposée' : id === '~ignorees' ? 'Ignorées' : nomPortee(id))
  return [...m.entries()].toSorted(([a], [b]) => rang(a) - rang(b) || a.localeCompare(b, 'fr')).map(([id, vs]) => ({ id, titre: titre(id), variables: vs.toSorted((a, b) => a.key.localeCompare(b.key)) }))
}

export function decisionsImport(a: ApercuImport, services: Record<string, ChoixService>, variables: Record<string, string>): DecisionsImport {
  const s = Object.fromEntries(a.services.map((x) => [x.name, services[x.name] ?? x.default_decision]))
  const v: Record<string, string> = {}
  for (const x of a.variables) {
    const c = variables[x.key]
    if (c !== undefined && c !== x.default_decision) v[x.key] = c
  }
  return { services: s, variables: v }
}

export function bilanImport(a: ApercuImport | null, services: Record<string, ChoixService>, variables: Record<string, string>, existants: string[] = []): { creer: number; remplacer: number; routes: number; variables: number; bloque: string } {
  if (!a) return { creer: 0, remplacer: 0, routes: 0, variables: 0, bloque: '' }
  const choix = (s: ServiceImport) => services[s.name] ?? s.default_decision
  const portees = porteesImport(a, existants, services)
  const presents = new Set(portees)
  const bloque = a.env.errors.length ? `.env : ligne ${a.env.errors[0].line}, ${a.env.errors[0].message}` : ''
  return {
    creer: a.services.filter((s) => choix(s) === 'create').length,
    remplacer: a.services.filter((s) => choix(s) === 'update').length,
    routes: a.routes.filter((r) => r.status === 'new' && presents.has(r.service)).length,
    variables: a.variables.filter((v) => decisionVariable(v, variables, portees) !== 'skip').length,
    bloque,
  }
}

export function texteChamp(v: unknown): string {
  if (v === null || v === undefined) return '—'
  const t = typeof v === 'string' ? v : JSON.stringify(v)
  return t.length > 160 ? `${t.slice(0, 159)}…` : t
}

export function remarquesParService(r: RemarqueImport[]): [string, RemarqueImport[]][] {
  const m = new Map<string, RemarqueImport[]>()
  for (const x of r) m.set(x.service ?? '', [...(m.get(x.service ?? '') ?? []), x])
  return [...m.entries()].toSorted(([a], [b]) => (a === '' ? -1 : b === '' ? 1 : a.localeCompare(b, 'fr')))
}

export interface VolumeDocker { name: string; managed: boolean; adopted: { at: string; by: { sub: string; name: string }; released_at: string | null } | null }
export interface ReseauDocker { name: string; managed: boolean; adopted: VolumeDocker['adopted'] }
export const adoptes = (liste: { name: string; adopted: VolumeDocker['adopted'] }[]) => new Set(liste.filter((x) => x.adopted && !x.adopted.released_at).map((x) => x.name))


export const sourceIp = (s: SourceIp) => (s === 'config' ? 'configurée' : s === 'detected' ? 'détectée' : 'inconnue')
export const ttlDns = (ttl: number) => (ttl === 1 ? 'Auto' : ttl % 3600 === 0 ? `${ttl / 3600} h` : ttl % 60 === 0 ? `${ttl / 60} min` : `${ttl} s`)
export const modeDns = (proxied: boolean | null): { label: string; tone: Tone } => (proxied === null ? { label: '—', tone: '' } : proxied ? { label: 'Proxied', tone: 'info' } : { label: 'DNS seul', tone: '' })

export function dnsRoute(r: Route): { label: string; tone: Tone } {
  if (!r.dns?.managed) return { label: 'Non géré', tone: '' }
  return { label: r.dns.proxied ? 'Quai · proxied' : 'Quai · DNS seul', tone: 'ok' }
}

export function filtrerEnregistrements(records: EnregistrementDns[], requete: string, geresSeulement: boolean): EnregistrementDns[] {
  const mots = requete.toLocaleLowerCase('fr').split(/\s+/).filter(Boolean)
  return records
    .filter((r) => (!geresSeulement || r.managed) && mots.every((m) => [r.type, r.name, r.content, r.comment ?? '', ...r.services].join(' ').toLocaleLowerCase('fr').includes(m)))
    .toSorted((a, b) => a.name.localeCompare(b.name, 'fr') || a.type.localeCompare(b.type))
}

const ACTIONS_DNS: Record<ActionDns, { label: string; tone: Tone }> = {
  create: { label: 'Créer', tone: 'ok' },
  update: { label: 'Modifier', tone: 'info' },
  delete: { label: 'Supprimer', tone: 'dgr' },
  unchanged: { label: 'Inchangé', tone: '' },
}
export interface LignePlanDns { action: ActionDns; label: string; tone: Tone; type: string; contenu: string; ancien: string | null; nonGere: boolean }

export function lignesPlan(p: PlanDns): LignePlanDns[] {
  return p.plan.map((e) => {
    const avant = e.record_id ? p.records.find((r) => r.id === e.record_id) : undefined
    const info = ACTIONS_DNS[e.action] ?? { label: e.action, tone: '' as Tone }
    const ancien = avant && e.action === 'update' ? `${avant.type === e.type ? '' : `${avant.type} `}${avant.content}${avant.proxied === null || avant.proxied === p.proxied ? '' : avant.proxied ? ' (proxied)' : ' (DNS seul)'}` : null
    return { action: e.action, label: info.label, tone: info.tone, type: e.type, contenu: e.content, ancien, nonGere: e.unmanaged }
  })
}

export function resumePlan(p: PlanDns): string {
  if (!p.zone) return `Aucune zone Cloudflare ne contient ${p.domain}.`
  const n = (a: ActionDns) => p.plan.filter((e) => e.action === a).length
  const morceaux = [n('create') ? `${pluriel(n('create'), 'enregistrement')} à créer` : '', n('update') ? `${pluriel(n('update'), 'enregistrement')} à modifier` : '', n('delete') ? `${pluriel(n('delete'), 'enregistrement')} à supprimer` : ''].filter(Boolean)
  return morceaux.length ? `${morceaux.join(', ')} dans ${p.zone.name}.` : `Déjà à jour dans ${p.zone.name}.`
}

export const remplacementsNonGeres = (p: PlanDns) => lignesPlan(p).filter((l) => l.nonGere && l.action !== 'unchanged').map((l) => `${l.type} ${l.ancien ?? '(existant)'} → ${l.action === 'delete' ? 'supprimé' : l.contenu}`)

export function messageResultatDns(r: ResultatDns): { texte: string; tone: Tone } {
  switch (r.result) {
    case 'created': return { texte: 'Enregistrement DNS créé.', tone: 'ok' }
    case 'updated': return { texte: 'Enregistrement DNS mis à jour.', tone: 'ok' }
    case 'unchanged': return { texte: 'Enregistrement DNS déjà à jour.', tone: 'ok' }
    case 'needs_confirm': return { texte: r.message || 'Un enregistrement existant n’est pas géré par Quai : confirmation demandée.', tone: 'att' }
    case 'not_configured': return { texte: r.message || 'Fournisseur DNS non configuré : aucun enregistrement créé.', tone: 'att' }
    default: return { texte: r.message || 'L’enregistrement DNS n’a pas pu être créé.', tone: 'dgr' }
  }
}

export const resultatDnsDeRoute = (r: RouteCreee): ResultatDns | null => (r.dns && 'result' in r.dns ? r.dns : null)

const JOURS = ['dimanche', 'lundi', 'mardi', 'mercredi', 'jeudi', 'vendredi', 'samedi']
const NOMS_JOURS = ['SUN', 'MON', 'TUE', 'WED', 'THU', 'FRI', 'SAT']
const deux = (n: number) => String(n).padStart(2, '0')
const entier = (v: string, min: number, max: number) => (/^\d{1,2}$/.test(v) && Number(v) >= min && Number(v) <= max ? Number(v) : null)
const jourSemaine = (v: string) => (/^[0-7]$/.test(v) ? Number(v) % 7 : NOMS_JOURS.indexOf(v.toUpperCase()) >= 0 ? NOMS_JOURS.indexOf(v.toUpperCase()) : null)
const pas = (v: string) => { const m = /^\*\/(\d{1,2})$/.exec(v); return m && Number(m[1]) > 0 ? Number(m[1]) : null }

export function planificationLisible(cron: string | null | undefined): string {
  const texte = cron?.trim().replace(/\s+/g, ' ') ?? ''
  if (!texte) return 'Lancement manuel seulement'
  const champs = texte.split(' ')
  if (champs.length !== 5) return texte
  const [mi, h, jm, mo, js] = champs
  if (mo !== '*') return texte
  const minute = entier(mi, 0, 59)
  if (h === '*' && jm === '*' && js === '*') {
    if (minute === 0) return 'Toutes les heures'
    if (minute !== null) return `Toutes les heures, à la minute ${minute}`
    const p = pas(mi)
    return p === 1 ? 'Toutes les minutes' : p ? `Toutes les ${p} minutes` : texte
  }
  if (minute === null) return texte
  const heureFixe = entier(h, 0, 23)
  if (heureFixe === null) {
    const p = pas(h)
    if (!p || jm !== '*' || js !== '*') return texte
    return `${p === 1 ? 'Toutes les heures' : `Toutes les ${p} heures`}${minute ? `, à la minute ${minute}` : ''}`
  }
  const a = `à ${deux(heureFixe)}:${deux(minute)}`
  if (jm === '*' && js === '*') return `Tous les jours ${a}`
  if (jm === '*') {
    const j = jourSemaine(js)
    if (j !== null) return `Tous les ${JOURS[j]}s ${a}`
    return /^(1-5|MON-FRI)$/i.test(js) ? `Du lundi au vendredi ${a}` : texte
  }
  const jour = js === '*' ? entier(jm, 1, 31) : null
  return jour ? `Le ${jour === 1 ? '1er' : jour} de chaque mois ${a}` : texte
}

const PERIODES: [keyof Retention, string, string][] = [['hourly', 'horaire', 'horaires'], ['daily', 'quotidien', 'quotidiens'], ['weekly', 'hebdomadaire', 'hebdomadaires'], ['monthly', 'mensuel', 'mensuels']]
export function retentionLisible(r: Retention | null | undefined): string {
  const morceaux = PERIODES.filter(([k]) => (r?.[k] ?? 0) > 0).map(([k, un, plusieurs]) => pluriel(r?.[k] ?? 0, un, plusieurs))
  return morceaux.length ? morceaux.join(' · ') : 'Dernier instantané seulement'
}

const UNITES = ['o', 'ko', 'Mo', 'Go', 'To', 'Po']
export function taille(octets: number | null | undefined): string {
  if (octets === null || octets === undefined || !Number.isFinite(octets) || octets < 0) return '—'
  let v = octets
  let i = 0
  while (v >= 1000 && i < UNITES.length - 1) { v /= 1000; i++ }
  if (i > 0 && Number(v.toFixed(1)) >= 1000 && i < UNITES.length - 1) { v /= 1000; i++ }
  return `${v.toLocaleString('fr-FR', { maximumFractionDigits: i === 0 || v >= 100 ? 0 : 1 })} ${UNITES[i]}`
}

const GENRES_CIBLE: Record<GenreCible, string> = { postgres: 'PostgreSQL', volumes: 'Volumes Docker', etat: 'État de Quai' }
export const nomGenreCible = (g: GenreCible) => GENRES_CIBLE[g] ?? g
const GENRES_ELEMENT: Record<GenreElement, string> = { postgres: 'base', volume: 'volume', etat: 'état' }
export const nomGenreElement = (g: GenreElement) => GENRES_ELEMENT[g] ?? g

const RESULTATS_SAUVEGARDE: Record<ResultatSauvegarde, { label: string; tone: Tone }> = { running: { label: 'En cours', tone: 'att' }, succeeded: { label: 'Réussi', tone: 'ok' }, failed: { label: 'Échec', tone: 'dgr' } }
export const resultatSauvegarde = (r: ResultatSauvegarde) => RESULTATS_SAUVEGARDE[r] ?? { label: r, tone: '' as Tone }
export const etatCible = (c: CibleSauvegarde): { label: string; tone: Tone } => (c.last_run ? resultatSauvegarde(c.last_run.result) : { label: 'Jamais lancée', tone: '' })

export function integrite(s: Instantane): { label: string; tone: Tone } {
  if (s.verification === 'verified') return { label: s.verified_at ? `Vérifié le ${dateHeure(s.verified_at)}` : 'Vérifié', tone: 'ok' }
  if (s.verification === 'failed') return { label: `Échec${s.verification_message ? ` : ${s.verification_message}` : ''}`, tone: 'dgr' }
  return { label: 'Blocs présents, non vérifié', tone: '' }
}

export function contenuCible(c: Pick<CibleSauvegarde, 'kind' | 'postgres' | 'volumes'>): string {
  if (c.kind === 'postgres') {
    const p = c.postgres
    const hote = p?.host ?? 'postgres-main'
    return p?.databases.length ? `pg_dump de ${pluriel(p.databases.length, 'base')} de ${hote} : ${p.databases.join(', ')}` : `pg_dump de toutes les bases de ${hote}`
  }
  if (c.kind === 'volumes') return c.volumes.length ? `${pluriel(c.volumes.length, 'volume')} : ${c.volumes.map((v) => (v.pause ? `${v.name} (pause)` : v.name)).join(', ')}` : 'Aucun volume'
  return 'Base SQLite de Quai, coffre chiffré compris'
}

export function echecsExecution(e: Execution | null | undefined): string[] {
  if (e?.result !== 'failed') return []
  const elements = e.elements.filter((x) => x.result === 'failed').map((x) => `${x.name} : ${x.message || 'échec'}`)
  return elements.length ? elements : [e.message || 'échec']
}

export function detailExecution(e: Execution): string {
  const qui = e.trigger === 'scheduled' ? 'planifié' : (e.author?.name || e.author?.sub || 'manuel')
  return [dateHeure(e.started_at), qui, e.result === 'running' ? 'en cours' : duree(e.started_at, e.finished_at), e.total_size !== null ? taille(e.total_size) : '', e.uploaded_size !== null ? `${taille(e.uploaded_size)} envoyés` : ''].filter(Boolean).join(' · ')
}

export const hoteEndpoint = (endpoint: string | null) => (endpoint ?? '').replace(/^https?:\/\//, '').replace(/\/+$/, '')

export function ligneDestination(d: DestinationSauvegarde, total: number | null): string {
  if (!d.configured) return 'Aucune destination configurée : rien n’est encore envoyé.'
  return ['Chiffrés avant l’envoi', `${hoteEndpoint(d.endpoint)}, bucket ${d.bucket ?? ''}${d.region ? ` (${d.region})` : ''}`, total !== null ? `${taille(total)} au total` : ''].filter(Boolean).join(' · ')
}

export function texteActivite(a: Activite): string {
  const depuis = ` depuis ${heure(a.started_at)}`
  switch (a.kind) {
    case 'run': return `Backup de ${a.target ?? 'une cible'} en cours${depuis}`
    case 'verify': return `Vérification de ${a.snapshot ?? 'un instantané'}${a.target ? ` (${a.target})` : ''} en cours${depuis}`
    case 'restore': return `Restauration depuis ${a.snapshot ?? 'un instantané'} en cours${depuis}`
    case 'refresh': return `Relecture de l’index des instantanés${depuis}`
    case 'configure': return `Configuration de la destination${depuis}`
    default: return `Opération en cours${depuis}`
  }
}

export const enActivite = (r: ResumeSauvegardes | null) => !!r?.activity || !!r?.targets.some((c) => c.last_run?.result === 'running')

export function resumeVueSauvegardes(r: ResumeSauvegardes | null): { titre: string; detail: string; tone: Tone } | null {
  if (!r) return null
  if (!r.destination.configured) return { titre: 'Backups non configurés', detail: 'Aucune destination S3 : rien n’est sauvegardé.', tone: 'att' }
  const dernier = r.targets.map((c) => c.last_snapshot).filter((s): s is Instantane => !!s).toSorted((a, b) => b.date.localeCompare(a.date))[0]
  const echecs = r.targets.filter((c) => c.last_run?.result === 'failed').map((c) => c.name)
  const alteres = r.targets.filter((c) => c.last_snapshot?.verification === 'failed').map((c) => c.name)
  const titre = dernier ? `Dernier backup ${dateHeure(dernier.date)}` : 'Aucun instantané'
  if (echecs.length) return { titre, detail: `Dernière exécution en échec : ${echecs.join(', ')}`, tone: 'dgr' }
  if (alteres.length) return { titre, detail: `Vérification en échec : ${alteres.join(', ')}`, tone: 'dgr' }
  if (!r.targets.length) return { titre, detail: 'Aucune cible de backup.', tone: 'att' }
  return { titre, detail: `${pluriel(r.snapshots, 'instantané')} · ${taille(r.total_size)}`, tone: dernier ? 'ok' : 'att' }
}

export const modesRestauration = (g: GenreElement): ('original' | 'copy')[] => (g === 'etat' ? ['copy'] : ['original', 'copy'])
export const copieParDefaut = (element: string, g: GenreElement) => (g === 'postgres' ? `${element}_restauree_AAAAMMJJHHMM` : g === 'volume' ? `${element}-restaure-AAAAMMJJHHMM` : 'restaurations/<id>/quai.db')

export function demandeRestauration(element: string, mode: 'original' | 'copy', copie: string, saisie: string): DemandeRestauration | null {
  if (!element || saisie !== element) return null
  const nom = copie.trim()
  return { element, mode, ...(mode === 'copy' && nom ? { copy_name: nom } : {}), confirm: true, confirm_name: saisie }
}

export const NOM_CIBLE = /^[A-Za-z0-9_-][A-Za-z0-9_.-]{0,63}$/
const NOM_BASE = /^[A-Za-z_][A-Za-z0-9_-]{0,62}$/
const NOM_VOLUME = /^[A-Za-z0-9][A-Za-z0-9_.-]{0,127}$/
const HOTE = /^[A-Za-z0-9_.][A-Za-z0-9_.-]{0,252}$/

export interface FormCible {
  id: number | null
  name: string
  kind: GenreCible
  enabled: boolean
  schedule: string
  retention: Retention
  host: string
  port: number
  network: string
  image: string
  user: string
  scope: string
  key: string
  databases: string
  volumes: VolumeCible[]
}

export function formCible(c?: CibleSauvegarde | null): FormCible {
  const p = c?.postgres
  return {
    id: c?.id ?? null, name: c?.name ?? '', kind: c?.kind ?? 'postgres', enabled: c?.enabled ?? true, schedule: c ? (c.schedule ?? '') : '0 3 * * *',
    retention: { ...(c?.retention ?? { hourly: 0, daily: 7, weekly: 4, monthly: 6 }) },
    host: p?.host ?? 'postgres-main', port: p?.port ?? 5432, network: p?.network ?? 'postgres-net', image: p?.image ?? 'postgres:17-alpine', user: p?.user ?? 'postgres',
    scope: p?.password.scope ?? COMMUN, key: p?.password.key ?? '', databases: p?.databases.join(', ') ?? '',
    volumes: c?.volumes.length ? c.volumes.map((v) => ({ ...v })) : [{ name: '', pause: false }],
  }
}

export const listeBases = (texte: string) => texte.split(/[\s,]+/).filter(Boolean)

export function validerCible(f: FormCible): string[] {
  const erreurs: string[] = []
  if (!NOM_CIBLE.test(f.name.trim())) erreurs.push('Nom : lettres, chiffres, - _ ., 64 caractères au plus.')
  if (f.schedule.trim() && f.schedule.trim().split(/\s+/).length !== 5) erreurs.push('Planification : cron à 5 champs (minute heure jour mois jour-de-semaine), ou vide pour un lancement manuel.')
  if (PERIODES.some(([k]) => !Number.isInteger(f.retention[k]) || f.retention[k] < 0 || f.retention[k] > 1000)) erreurs.push('Rétention : nombres entiers de 0 à 1000.')
  if (f.kind === 'postgres') {
    if (!HOTE.test(f.host.trim())) erreurs.push('Hôte PostgreSQL invalide.')
    if (!Number.isInteger(f.port) || f.port < 1 || f.port > 65535) erreurs.push('Port : de 1 à 65535.')
    if (!NOM_VOLUME.test(f.network.trim())) erreurs.push('Réseau Docker invalide.')
    if (!f.image.trim() || /\s/.test(f.image.trim())) erreurs.push('Image invalide.')
    if (!NOM_BASE.test(f.user.trim())) erreurs.push('Utilisateur PostgreSQL invalide.')
    if (!f.scope.trim() || !CLE_VALIDE.test(f.key.trim())) erreurs.push('Mot de passe : portée et clé d’une entrée du coffre.')
    const fautives = listeBases(f.databases).filter((b) => !NOM_BASE.test(b))
    if (fautives.length) erreurs.push(`Bases invalides : ${fautives.join(', ')}.`)
  }
  if (f.kind === 'volumes') {
    const noms = f.volumes.map((v) => v.name.trim()).filter(Boolean)
    if (!noms.length) erreurs.push('Au moins un volume.')
    const fautifs = noms.filter((n) => !NOM_VOLUME.test(n))
    if (fautifs.length) erreurs.push(`Volumes invalides : ${fautifs.join(', ')}.`)
    const doubles = noms.filter((n, i) => noms.indexOf(n) !== i)
    if (doubles.length) erreurs.push(`Volumes en double : ${[...new Set(doubles)].join(', ')}.`)
  }
  return erreurs
}

export function corpsCible(f: FormCible): SaisieCible {
  const base: SaisieCible = { name: f.name.trim(), kind: f.kind, enabled: f.enabled, schedule: f.schedule.trim().replace(/\s+/g, ' ') || null, retention: { ...f.retention } }
  if (f.kind === 'postgres') return { ...base, postgres: { host: f.host.trim(), port: f.port, network: f.network.trim(), image: f.image.trim(), user: f.user.trim(), password: { scope: f.scope.trim(), key: f.key.trim() }, databases: listeBases(f.databases) } }
  if (f.kind === 'volumes') return { ...base, volumes: f.volumes.filter((v) => v.name.trim()).map((v) => ({ name: v.name.trim(), pause: v.pause })) }
  return base
}

export interface FormDestination { endpoint: string; region: string; bucket: string; prefix: string; access_key_id: string; secret_access_key: string; backup_key: string }

export const formDestination = (d?: DestinationSauvegarde | null): FormDestination => ({
  endpoint: d?.endpoint ?? '', region: d?.region ?? '', bucket: d?.bucket ?? '', prefix: d?.prefix ?? '', access_key_id: d?.access_key_id ?? '', secret_access_key: '', backup_key: '',
})

export function cleBackupValide(texte: string): boolean {
  const t = texte.trim()
  if (!/^[A-Za-z0-9+/]+={0,2}$/.test(t) || t.length % 4) return false
  try { return atob(t).length === 32 } catch { return false }
}

export function validerDestination(f: FormDestination, configuree: boolean): string[] {
  const erreurs: string[] = []
  if (!/^https:\/\/[^\s/?#@]+\/?$/.test(f.endpoint.trim())) erreurs.push('Endpoint : https://hôte[:port], sans chemin.')
  if (!/^[A-Za-z0-9_-]{1,64}$/.test(f.region.trim())) erreurs.push('Région requise (lettres, chiffres, - et _).')
  if (!/^[a-z0-9][a-z0-9.-]{1,61}[a-z0-9]$/.test(f.bucket.trim())) erreurs.push('Bucket : 3 à 63 caractères, minuscules, chiffres, . et -.')
  if (!f.access_key_id.trim()) erreurs.push('Identifiant d’accès requis.')
  if (!configuree && !f.secret_access_key) erreurs.push('Secret d’accès requis à la première configuration.')
  if (f.backup_key.trim() && !cleBackupValide(f.backup_key)) erreurs.push('Clé de backup : 32 octets en base64.')
  return erreurs
}

export function corpsDestination(f: FormDestination): SaisieDestination {
  return {
    endpoint: f.endpoint.trim(), region: f.region.trim(), bucket: f.bucket.trim(), prefix: f.prefix.trim(), access_key_id: f.access_key_id.trim(),
    ...(f.secret_access_key ? { secret_access_key: f.secret_access_key } : {}), ...(f.backup_key.trim() ? { backup_key: f.backup_key.trim() } : {}),
  }
}

export type PublicationQuai = { version: string; tag: string; published_at: string | null; notes: string; url: string }
export type ProgressionMaj = { id: number; to: string; step: string; started_at: string }
export type LigneMaj = {
  id: number; from: string; to: string; sub: string; name: string; started_at: string; finished_at: string | null
  state: string; step: string | null; proxy: string | null; message: string | null; state_copy: string | null
}
export type EtatMiseAJour = {
  current: string; target: string; enabled: boolean; disabled_reason: string | null; latest: PublicationQuai | null; releases: PublicationQuai[]
  checked_at: string | null; check_error: string | null; in_progress: ProgressionMaj | null; history: LigneMaj[]
}

const ETAPES_MAJ: Record<string, string> = {
  telechargement: 'Téléchargement', verification: 'Vérification de la signature', extraction: 'Extraction', controle: 'Contrôle des binaires',
  copie_etat: 'Copie de l’état', remplacement: 'Remplacement des binaires', redemarrage: 'Redémarrage',
}
const ETATS_MAJ: Record<string, string> = { en_cours: 'En cours', redemarrage: 'Redémarrage', reussie: 'Réussie', echec: 'Échec', annulee: 'Annulée, version précédente rétablie' }
const PROXY_MAJ: Record<string, string> = { inchange: 'inchangé', reussi: 'mis à jour', echec: 'échec', non_demarre: 'non démarré', annule: 'version précédente rétablie' }
export const etapeMaj = (e: string | null | undefined) => (e ? (ETAPES_MAJ[e] ?? e) : '')
export const etatMaj = (e: string) => ETATS_MAJ[e] ?? e
export const proxyMaj = (e: string | null) => (e ? (PROXY_MAJ[e] ?? e) : '')
export const majEnCours = (m: EtatMiseAJour | null) => !!m && (!!m.in_progress || m.history.some((l) => l.state === 'en_cours' || l.state === 'redemarrage'))

const enc = encodeURIComponent
const get = <T>(p: string) => requete<T>('GET', p)
const post = <T>(p: string, b: unknown = {}) => requete<T>('POST', p, b)
const put = <T>(p: string, b: unknown) => requete<T>('PUT', p, b)

export const quaiApi = {
  me: () => get<QuaiMe>('/me'),
  sante: () => get<{ status: string; version: string }>('/healthz'),
  services: () => get<Services>('/services'),
  service: (nom: string) => get<Service>(`/services/${enc(nom)}`),
  creerService: (d: DefinitionService) => post<Service>('/services', d),
  modifierService: (nom: string, d: DefinitionService) => put<Service>(`/services/${enc(nom)}`, d),
  demarrer: (nom: string) => post<Service>(`/services/${enc(nom)}/start`),
  arreter: (nom: string) => post<Service>(`/services/${enc(nom)}/stop`),
  redemarrer: (nom: string) => post<Service>(`/services/${enc(nom)}/restart`),
  reconciliation: () => get<Reconciliation>('/reconciliation'),
  routes: () => get<{ routes: Route[] }>('/routes'),
  deploiements: (nom: string, avant?: number) => get<PageDeploiements>(`/services/${enc(nom)}/deployments?limit=20${avant ? `&before=${avant}` : ''}`),
  deployer: (nom: string, tag: string, digest?: string) => post<{ deployment: Deploiement }>(`/services/${enc(nom)}/deployments`, digest ? { tag, digest } : { tag }),
  tags: (nom: string) => get<TagsService>(`/services/${enc(nom)}/tags`),
  associerImage: (nom: string, image: string) => put<Service>(`/services/${enc(nom)}/image`, { image }),
  revenir: (nom: string, id: number) => post<{ deployment: Deploiement }>(`/services/${enc(nom)}/deployments/${id}/rollback`),
  annuler: (nom: string, id: number) => post<{ deployment: Deploiement; cancelling: boolean }>(`/services/${enc(nom)}/deployments/${id}/cancel`),
  evenements: (nom: string, id: number, signal: AbortSignal) => flux(`/services/${enc(nom)}/deployments/${id}/events`, signal),
  journal: (avant?: number, cible?: string) => get<Journal>(`/audit?limit=50${avant ? `&before=${avant}` : ''}${cible ? `&target=${enc(cible)}` : ''}`),
  coffre: () => get<Coffre>('/vault'),
  portee: (scope: string) => get<Portee>(`/vault/scopes/${enc(scope)}`),
  reveler: (scope: string, cle: string) => post<Revelation>(`/vault/scopes/${enc(scope)}/${enc(cle)}/reveal`, { confirm: true }),
  rechercher: (q: string) => get<Recherche>(`/vault/search?q=${enc(q)}`),
  brouillon: () => get<Brouillon>('/vault/draft'),
  ajouter: (operations: Operation[]) => post<Brouillon>('/vault/draft', { operations }),
  abandonner: () => requete<{ discarded: number }>('DELETE', '/vault/draft'),
  appliquer: (redeploy: boolean) => post<ResultatApplication>('/vault/draft/apply', { redeploy }),
  apercu: (c: Collage) => post<Apercu>('/vault/import/preview', c),
  importer: (c: Collage) => post<Brouillon & { added: number }>('/vault/import', c),
  reprendre: (nom: string) => post<{ deployment: Deploiement }>(`/services/${enc(nom)}/takeover`),
  rendre: (nom: string) => post<Service>(`/services/${enc(nom)}/handback`),
  liberer: (nom: string) => post<Service>(`/services/${enc(nom)}/release-origin`),
  volumes: () => get<{ volumes: VolumeDocker[] }>('/volumes'),
  reseaux: () => get<{ networks: ReseauDocker[] }>('/networks'),
  apercuCompose: (d: DemandeImport) => post<ApercuImport>('/import/compose/preview', d),
  importerCompose: (d: DemandeImport) => post<ResultatImport>('/import/compose', d),
  sauvegardes: () => get<ResumeSauvegardes>('/backups'),
  destination: () => get<DestinationSauvegarde>('/backups/destination'),
  configurerDestination: (d: SaisieDestination) => requete<ResultatDestination>('PUT', '/backups/destination', d),
  revelerCleBackup: () => post<{ backup_key: string; key_fingerprint: string }>('/backups/key/reveal', { confirm: true }),
  cibles: () => get<{ targets: CibleSauvegarde[] }>('/backups/targets'),
  creerCible: (c: SaisieCible) => post<CibleSauvegarde>('/backups/targets', c),
  modifierCible: (id: number, c: SaisieCible) => requete<CibleSauvegarde>('PUT', `/backups/targets/${id}`, c),
  supprimerCible: (id: number) => requete<void>('DELETE', `/backups/targets/${id}`),
  lancerCible: (id: number) => post<{ run: Execution }>(`/backups/targets/${id}/run`),
  executions: (cible?: string, avant?: number) => get<{ runs: Execution[]; next: number | null }>(`/backups/runs?limit=20${cible ? `&target=${enc(cible)}` : ''}${avant ? `&before=${avant}` : ''}`),
  execution: (id: number) => get<Execution>(`/backups/runs/${id}`),
  instantanes: (cible?: string) => get<{ snapshots: Instantane[] }>(`/backups/snapshots${cible ? `?target=${enc(cible)}` : ''}`),
  instantane: (id: string) => get<Instantane>(`/backups/snapshots/${enc(id)}`),
  relireInstantanes: () => post<{ snapshots: number }>('/backups/snapshots/refresh'),
  verifier: (id: string) => post<{ snapshot: string; target: string; verifying: true }>(`/backups/snapshots/${enc(id)}/verify`),
  restaurer: (id: string, d: DemandeRestauration) => post<{ restore: Restauration }>(`/backups/snapshots/${enc(id)}/restore`, d),
  restaurations: (avant?: number) => get<{ restores: Restauration[]; next: number | null }>(`/backups/restores?limit=20${avant ? `&before=${avant}` : ''}`),
  restauration: (id: number) => get<Restauration>(`/backups/restores/${id}`),
  registre: () => get<{ registry: Registre | null }>('/registry'),
  connecterRegistre: (jeton: string, organisation: string) => put<{ registry: Registre | null }>('/registry', corpsConnexion(jeton, organisation)),
  deconnecterRegistre: () => requete<void>('DELETE', '/registry'),
  imagesRegistre: () => get<{ images: ImageRegistre[] }>('/registry/images'),
  nettoyer: (garder: number | null, essai: boolean) => post<Nettoyage>('/images/prune', corpsNettoyage(garder, essai)),
  dns: () => get<InfoDns>('/dns'),
  dnsEnregistrements: (zone: string) => get<EnregistrementsZone>(`/dns/zones/${enc(zone)}/records`),
  dnsPlan: (domaine: string, proxied?: boolean) => get<PlanDns>(`/dns/domains/${enc(domaine)}${proxied === undefined ? '' : `?proxied=${proxied}`}`),
  dnsAppliquer: (domaine: string, choix: ChoixDns) => requete<ApplicationDns>('PUT', `/dns/domains/${enc(domaine)}`, choix),
  dnsRetirer: (domaine: string) => requete<void>('DELETE', `/dns/domains/${enc(domaine)}`),
  creerRoute: (def: DefinitionRoute) => post<RouteCreee>('/routes', def),
  supprimerRoute: (id: number) => requete<void>('DELETE', `/routes/${id}`),
  dumpInit: (nom: string) => get<DumpInit>(`/services/${enc(nom)}/init-dump`),
  envoyerDump: (nom: string, f: File) => put<DumpInit>(`/services/${enc(nom)}/init-dump?filename=${enc(f.name)}`, f),
  supprimerDump: (nom: string) => requete<void>('DELETE', `/services/${enc(nom)}/init-dump`),
  miseAJour: () => get<EtatMiseAJour>('/update'),
  verifierMiseAJour: () => post<EtatMiseAJour>('/update/check'),
  mettreAJour: (version: string) => post<{ in_progress: ProgressionMaj }>('/update', { version, confirm: true }),
}

export const LIENS_QUAI: { id: string | undefined; label: string; icon: NomIconeQuai; admin?: boolean }[] = [
  { id: undefined, label: 'Vue d’ensemble', icon: 'chart' },
  { id: 'coffre', label: 'Variables et secrets', icon: 'cle' },
  { id: 'registre', label: 'Registre', icon: 'telecharge' },
  { id: 'dns', label: 'DNS', icon: 'globe' },
  { id: 'sondes', label: 'Disponibilité', icon: 'onde' },
  { id: 'alertes', label: 'Alertes', icon: 'cloche' },
  { id: 'backups', label: 'Backups', icon: 'cadenas' },
  { id: 'journal', label: 'Journal', icon: 'histoire' },
  { id: 'mise-a-jour', label: 'Mise à jour', icon: 'actualise' },
  { id: 'import', label: 'Import depuis Dokploy', icon: 'telecharge', admin: true },
]
export const liensQuai = (d: QuaiDroits | null | undefined) => LIENS_QUAI.filter((l) => !l.admin || permissionsQuai(d).administrer)

export const SECTIONS_SERVICE = ['service', 'service-nouveau', 'service-modifier']
export const lienQuaiActif = (id: string | undefined, section: string | undefined) => (id === undefined ? !section || SECTIONS_SERVICE.includes(section) : section === id)
