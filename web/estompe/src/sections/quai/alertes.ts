import { ApiError, requestAt } from '../../lib/api'
import { messageOf } from '../../lib/ui'
import { dateHeure, QUAI_URL, type Tone } from './quai'

export type GenreRegle = 'service_down' | 'healthcheck_failed' | 'disk' | 'memory' | 'certificate' | 'probe_down' | 'quai_update' | 'backup_failed' | 'deploy_failed' | 'container_restart'
export type Severite = 'info' | 'warning' | 'critical'
export type GenreCanal = 'webhook' | 'discord' | 'ntfy' | 'email' | 'estompe_push'
export type PermissionPush = 'quai:read' | 'quai:operate' | 'quai:admin'
export type PorteeSilence = 'global' | 'rule' | 'service' | 'rule_service'

export interface DefinitionRegle { name: string; kind: GenreRegle; enabled: boolean; severity: Severite; threshold: number | null; for_s: number; service: string | null; notify_resolved: boolean; channels: number[] }
export interface Regle extends DefinitionRegle { id: number; created_at: string; updated_at: string }
export interface Canal { id: number; name: string; kind: GenreCanal; enabled: boolean; config: Record<string, unknown>; secrets: string[]; target: string; last_sent_at: string | null; last_error: string | null; created_at: string; updated_at: string }
export interface Canaux { channels: Canal[]; available_kinds: GenreCanal[]; smtp_configured: boolean }
export interface SaisieCanal { name: string; kind: GenreCanal; enabled: boolean; config: Record<string, unknown>; secrets: Record<string, string | null> }
export interface Alerte { id: number; rule_id: number | null; rule_name: string; kind: GenreRegle; severity: Severite; subject: string; service: string | null; message: string; value: number | null; threshold: number | null; status: 'firing' | 'resolved'; started_at: string; resolved_at: string | null; last_seen_at: string; occurrences: number; silenced: boolean; acknowledged_at: string | null; acknowledged_by: string | null }
export interface EnAttente { rule_id: number; subject: string; since: string }
export interface ListeAlertes { alerts: Alerte[]; firing: number; pending: EnAttente[]; silenced: boolean }
export interface Silence { id: number; scope: PorteeSilence; rule_id: number | null; service: string | null; until: string; reason: string | null; created_by: string; created_at: string; active: boolean }
export interface DefinitionSilence { rule_id: number | null; service: string | null; duration_s: number; reason: string | null }
export interface MiseAJour { enabled: boolean; repository: string | null; current: string; latest: string | null; release_url: string | null; checked_at: string | null; error: string | null; available: boolean }

interface InfoGenre { label: string; detail: string; ponctuel: boolean; parService: boolean; seuil: { unite: '%' | 'jours'; min: number; max: number; defaut: number } | null; delai: number }
export const GENRES_REGLE: Record<GenreRegle, InfoGenre> = {
  service_down: { label: 'Service tombé', detail: 'service voulu démarré, arrêté, sans conteneur ou en boucle de redémarrage', ponctuel: false, parService: true, seuil: null, delai: 120 },
  healthcheck_failed: { label: 'Healthcheck en échec', detail: 'healthcheck Docker « unhealthy »', ponctuel: false, parService: true, seuil: null, delai: 300 },
  disk: { label: 'Disque', detail: 'un disque suivi au seuil ou au-delà', ponctuel: false, parService: false, seuil: { unite: '%', min: 1, max: 100, defaut: 90 }, delai: 300 },
  memory: { label: 'Mémoire', detail: 'mémoire de l’hôte au seuil ou au-delà', ponctuel: false, parService: false, seuil: { unite: '%', min: 1, max: 100, defaut: 90 }, delai: 300 },
  certificate: { label: 'Certificat', detail: 'certificat d’une sonde à moins du seuil', ponctuel: false, parService: true, seuil: { unite: 'jours', min: 1, max: 90, defaut: 14 }, delai: 0 },
  probe_down: { label: 'Sonde en panne', detail: 'sonde de disponibilité en panne', ponctuel: false, parService: true, seuil: null, delai: 0 },
  quai_update: { label: 'Mise à jour de Quai', detail: 'release de Quai plus récente que la version installée', ponctuel: false, parService: false, seuil: null, delai: 0 },
  backup_failed: { label: 'Sauvegarde échouée', detail: 'sauvegarde, vérification ou restauration en échec', ponctuel: true, parService: false, seuil: null, delai: 0 },
  deploy_failed: { label: 'Déploiement échoué', detail: 'déploiement en échec', ponctuel: true, parService: true, seuil: null, delai: 0 },
  container_restart: { label: 'Conteneur relancé', detail: 'conteneur relancé par Docker ou tué faute de mémoire', ponctuel: true, parService: true, seuil: null, delai: 0 },
}
export const LISTE_GENRES_REGLE = Object.keys(GENRES_REGLE) as GenreRegle[]
export const genreRegle = (k: GenreRegle): InfoGenre => GENRES_REGLE[k] ?? { label: k, detail: '', ponctuel: false, parService: false, seuil: null, delai: 0 }

const SEVERITES: Record<Severite, { label: string; tone: Tone; rang: number }> = {
  critical: { label: 'Critique', tone: 'dgr', rang: 0 },
  warning: { label: 'Avertissement', tone: 'att', rang: 1 },
  info: { label: 'Info', tone: 'info', rang: 2 },
}
export const LISTE_SEVERITES = Object.keys(SEVERITES) as Severite[]
export const severiteInfo = (s: Severite) => SEVERITES[s] ?? { label: s, tone: '' as Tone, rang: 3 }

export const GENRES_CANAL: Record<GenreCanal, { label: string; detail: string }> = {
  webhook: { label: 'Webhook', detail: 'POST JSON signé facultativement (HMAC-SHA256)' },
  discord: { label: 'Discord', detail: 'webhook d’un salon Discord' },
  ntfy: { label: 'ntfy', detail: 'publication sur un topic ntfy' },
  email: { label: 'E-mail', detail: 'par le SMTP de la plateforme' },
  estompe_push: { label: 'Push Estompe', detail: 'notification push aux comptes ayant la permission' },
}
export const nomGenreCanal = (g: GenreCanal) => GENRES_CANAL[g]?.label ?? g
export const PERMISSIONS_PUSH: PermissionPush[] = ['quai:read', 'quai:operate', 'quai:admin']

export function delaiLisible(s: number): string {
  if (!Number.isFinite(s) || s <= 0) return 'aussitôt'
  if (s < 60) return `${s} s`
  if (s % 3600 === 0) return `${s / 3600} h`
  if (s % 60 === 0) return `${s / 60} min`
  return `${Math.floor(s / 60)} min ${s % 60} s`
}

const nombre = (v: number) => v.toLocaleString('fr-FR', { maximumFractionDigits: 1 })
const valeurSeuil = (k: GenreRegle, v: number) => (genreRegle(k).seuil?.unite === 'jours' ? `${nombre(v)} ${v > 1 ? 'jours' : 'jour'}` : `${nombre(v)} %`)

export function conditionRegle(r: Pick<DefinitionRegle, 'kind' | 'threshold' | 'for_s' | 'service'>): string {
  const g = genreRegle(r.kind)
  let c = g.ponctuel ? 'à chaque évènement' : r.kind === 'certificate' && r.threshold !== null ? `moins de ${valeurSeuil(r.kind, r.threshold)}` : g.seuil && r.threshold !== null ? `${valeurSeuil(r.kind, r.threshold)} ou plus` : 'dès que vrai'
  if (!g.ponctuel && r.for_s > 0) c += ` pendant ${delaiLisible(r.for_s)}`
  if (r.service) c += ` · service ${r.service}`
  return c
}

export function canauxDeRegle(r: Pick<DefinitionRegle, 'channels'>, canaux: Canal[] | null): string {
  if (!r.channels.length) return 'aucun'
  if (!canaux) return `${r.channels.length} ${r.channels.length > 1 ? 'canaux' : 'canal'}`
  return r.channels.map((id) => canaux.find((c) => c.id === id)?.name ?? `n° ${id}`).join(', ')
}

export interface FormRegle { name: string; kind: GenreRegle; enabled: boolean; severity: Severite; threshold: number | null; for_s: number; service: string; notify_resolved: boolean; channels: number[] }
export function formRegle(r?: DefinitionRegle | null): FormRegle {
  if (r) return { name: r.name, kind: r.kind, enabled: r.enabled, severity: r.severity, threshold: r.threshold, for_s: r.for_s, service: r.service ?? '', notify_resolved: r.notify_resolved, channels: [...r.channels] }
  return { name: '', kind: 'service_down', enabled: true, severity: 'warning', threshold: null, for_s: GENRES_REGLE.service_down.delai, service: '', notify_resolved: true, channels: [] }
}

export function changerGenre(f: FormRegle, kind: GenreRegle): FormRegle {
  const g = genreRegle(kind)
  return { ...f, kind, threshold: g.seuil ? (f.threshold !== null && genreRegle(f.kind).seuil?.unite === g.seuil.unite ? f.threshold : g.seuil.defaut) : null, for_s: g.ponctuel ? 0 : f.kind === kind ? f.for_s : g.delai, service: g.parService ? f.service : '', notify_resolved: g.ponctuel ? false : f.notify_resolved }
}

export function validerRegle(f: FormRegle): string[] {
  const e: string[] = []
  const g = genreRegle(f.kind)
  const n = f.name.trim()
  if (!n || [...n].length > 100) e.push('Nom : de 1 à 100 caractères.')
  if (g.seuil && (f.threshold === null || !Number.isFinite(f.threshold) || f.threshold < g.seuil.min || f.threshold > g.seuil.max)) e.push(`Seuil : de ${g.seuil.min} à ${g.seuil.max} ${g.seuil.unite}.`)
  if (!Number.isInteger(f.for_s) || f.for_s < 0 || f.for_s > 86400) e.push('Délai : de 0 à 86 400 s (24 h).')
  else if (g.ponctuel && f.for_s !== 0) e.push('Délai : sans objet pour un évènement ponctuel.')
  if (new Set(f.channels).size > 20) e.push('Canaux : 20 au plus.')
  return e
}

export function corpsRegle(f: FormRegle): DefinitionRegle {
  const g = genreRegle(f.kind)
  return { name: f.name.trim(), kind: f.kind, enabled: f.enabled, severity: f.severity, threshold: g.seuil ? f.threshold : null, for_s: g.ponctuel ? 0 : f.for_s, service: g.parService ? f.service.trim() || null : null, notify_resolved: g.ponctuel ? false : f.notify_resolved, channels: [...new Set(f.channels)].toSorted((a, b) => a - b) }
}

export interface FormCanal { name: string; kind: GenreCanal; enabled: boolean; url: string; secret: string; token: string; server: string; topic: string; to: string; permission: PermissionPush; effacerSecret: boolean; effacerJeton: boolean }
const texteConfig = (c: Record<string, unknown> | undefined, k: string) => (typeof c?.[k] === 'string' ? (c[k] as string) : '')
export function formCanal(c?: Canal | null, kind: GenreCanal = 'webhook'): FormCanal {
  const to = Array.isArray(c?.config.to) ? (c.config.to as unknown[]).filter((x): x is string => typeof x === 'string').join(', ') : ''
  const p = texteConfig(c?.config, 'permission') as PermissionPush
  return { name: c?.name ?? '', kind: c?.kind ?? kind, enabled: c?.enabled ?? true, url: '', secret: '', token: '', server: texteConfig(c?.config, 'server'), topic: texteConfig(c?.config, 'topic'), to, permission: PERMISSIONS_PUSH.includes(p) ? p : 'quai:read', effacerSecret: false, effacerJeton: false }
}

export const secretPose = (c: Canal | null | undefined, f: FormCanal, cle: string) => !!c && c.kind === f.kind && c.secrets.includes(cle)
export const listeAdresses = (texte: string) => texte.split(/[\s,;]+/).map((a) => a.trim()).filter(Boolean)
const ADRESSE = /^[^\s@]+@[^\s@]+\.[^\s@]+$/
const TOPIC = /^[A-Za-z0-9_-]{1,64}$/

function urlValide(v: string): boolean {
  try { const u = new URL(v.trim()); return (u.protocol === 'https:' || u.protocol === 'http:') && !!u.hostname } catch { return false }
}

export function validerCanal(f: FormCanal, c: Canal | null = null): string[] {
  const e: string[] = []
  const n = f.name.trim()
  if (!n || [...n].length > 100) e.push('Nom : de 1 à 100 caractères.')
  if (f.kind === 'webhook' || f.kind === 'discord') {
    if (!f.url.trim() && !secretPose(c, f, 'url')) e.push('URL : requise.')
    else if (f.url.trim() && !urlValide(f.url)) e.push('URL : adresse https attendue.')
    else if (f.kind === 'discord' && f.url.trim() && !/\/api\/webhooks\//.test(f.url)) e.push('URL : webhook Discord attendu (https://discord.com/api/webhooks/…).')
  }
  if (f.kind === 'webhook' && f.secret && f.secret.length < 16) e.push('Secret de signature : 16 caractères au moins.')
  if (f.kind === 'ntfy') {
    if (f.server.trim() && !urlValide(f.server)) e.push('Serveur ntfy : adresse https attendue.')
    if (!TOPIC.test(f.topic.trim())) e.push('Topic : de 1 à 64 caractères parmi A-Z, a-z, 0-9, - et _.')
  }
  if (f.kind === 'email') {
    const to = listeAdresses(f.to)
    if (!to.length || to.length > 10) e.push('Destinataires : de 1 à 10 adresses.')
    else if (to.some((a) => !ADRESSE.test(a))) e.push('Destinataires : adresse invalide.')
  }
  if (f.kind === 'estompe_push' && !PERMISSIONS_PUSH.includes(f.permission)) e.push('Permission : quai:read, quai:operate ou quai:admin.')
  return e
}

export function corpsCanal(f: FormCanal, c: Canal | null = null): SaisieCanal {
  const memeGenre = !!c && c.kind === f.kind
  const secrets: Record<string, string | null> = {}
  const config: Record<string, unknown> = {}
  const facultatif = (cle: string, valeur: string, effacer: boolean) => {
    if (valeur) secrets[cle] = valeur
    else if (c && (effacer || !memeGenre)) secrets[cle] = null
  }
  if (f.kind === 'webhook' || f.kind === 'discord') { if (f.url.trim()) secrets.url = f.url.trim() }
  if (f.kind === 'webhook') facultatif('secret', f.secret, f.effacerSecret)
  if (f.kind === 'ntfy') {
    if (f.server.trim()) config.server = f.server.trim().replace(/\/+$/, '')
    config.topic = f.topic.trim()
    facultatif('token', f.token.trim(), f.effacerJeton)
  }
  if (f.kind === 'email') config.to = listeAdresses(f.to)
  if (f.kind === 'estompe_push') config.permission = f.permission
  return { name: f.name.trim(), kind: f.kind, enabled: f.enabled, config, secrets }
}

export function genresProposes(c: Canaux | null, actuel?: GenreCanal): GenreCanal[] {
  const dispo = new Set<GenreCanal>(c?.available_kinds ?? [])
  if (actuel) dispo.add(actuel)
  return (Object.keys(GENRES_CANAL) as GenreCanal[]).filter((g) => dispo.has(g))
}

export function etatCanal(c: Canal): { label: string; tone: Tone } {
  if (!c.enabled) return { label: 'Désactivé', tone: '' }
  if (c.last_error) return { label: 'Dernier envoi en échec', tone: 'dgr' }
  if (c.last_sent_at) return { label: 'Actif', tone: 'ok' }
  return { label: 'Jamais utilisé', tone: '' }
}

export function raisonEchec(e: unknown, defaut: string): string {
  if (e instanceof ApiError && e.status === 502 && e.message) return `${defaut} : ${e.message}`
  return messageOf(e, defaut)
}

export function nomSujet(subject: string): string {
  const [genre, ...reste] = subject.split(':')
  const v = reste.join(':')
  if (genre === 'service') return v
  if (genre === 'host') return v === 'memory' ? 'mémoire de l’hôte' : v.startsWith('disk:') ? `disque ${v.slice(5)}` : `hôte ${v}`
  if (genre === 'probe') return `sonde n° ${v}`
  if (genre === 'backup') return v.startsWith('target/') ? `cible de backup n° ${v.slice(7)}` : v.startsWith('snapshot/') ? `instantané ${v.slice(9)}` : `backup ${v}`
  if (subject === 'quai') return 'Quai'
  return subject
}

export function lienSujet(subject: string): { section: string; id?: string } | null {
  const [genre, ...reste] = subject.split(':')
  const v = reste.join(':')
  if (genre === 'service' && v) return { section: 'service', id: v }
  if (genre === 'probe' && /^\d+$/.test(v)) return { section: 'sondes', id: v }
  if (genre === 'backup') return { section: 'backups' }
  return null
}

export function valeurAlerte(a: Pick<Alerte, 'kind' | 'value' | 'threshold'>): string {
  if (a.value === null || !Number.isFinite(a.value)) return ''
  const v = valeurSeuil(a.kind, a.value)
  if (!genreRegle(a.kind).seuil) return ''
  return a.threshold === null ? v : `${v} (seuil ${valeurSeuil(a.kind, a.threshold)})`
}

export function etatAlerte(a: Alerte): { label: string; tone: Tone } {
  if (a.status === 'resolved') return { label: 'Résolue', tone: 'ok' }
  if (a.silenced) return { label: 'En silence', tone: '' }
  if (a.acknowledged_at) return { label: 'Accusée', tone: 'info' }
  return { label: 'En cours', tone: severiteInfo(a.severity).tone }
}

export const peutAccuser = (a: Alerte) => a.status === 'firing' && !a.acknowledged_at
export const alertesEnCours = (l: Alerte[]) => l.filter((a) => a.status === 'firing').toSorted((a, b) => severiteInfo(a.severity).rang - severiteInfo(b.severity).rang || b.started_at.localeCompare(a.started_at))
export const historique = (l: Alerte[]) => l.filter((a) => a.status === 'resolved').toSorted((a, b) => (b.resolved_at ?? b.started_at).localeCompare(a.resolved_at ?? a.started_at))

export function resumeAlertes(l: ListeAlertes | null, silencesActifs = 0): { titre: string; detail: string; tone: Tone } {
  if (!l) return { titre: 'Alertes', detail: '', tone: '' }
  const en = alertesEnCours(l.alerts)
  const n = Math.max(l.firing, en.length)
  const critiques = en.filter((a) => a.severity === 'critical' && !a.silenced).length
  const morceaux: string[] = []
  if (critiques) morceaux.push(`${critiques} ${critiques > 1 ? 'critiques' : 'critique'}`)
  if (l.pending.length) morceaux.push(`${l.pending.length} en attente du délai`)
  if (silencesActifs) morceaux.push(`${silencesActifs} ${silencesActifs > 1 ? 'silences actifs' : 'silence actif'}`)
  else if (l.silenced) morceaux.push('silence actif')
  return { titre: n ? `${n} ${n > 1 ? 'alertes en cours' : 'alerte en cours'}` : 'Aucune alerte en cours', detail: morceaux.join(' · '), tone: critiques ? 'dgr' : n ? 'att' : 'ok' }
}

export function attentes(pending: EnAttente[], regles: Regle[], maintenant: Date = new Date()): { cle: string; regle: string; sujet: string; depuis: string; reste: string }[] {
  return pending.map((p) => {
    const r = regles.find((x) => x.id === p.rule_id)
    const ecoule = Math.max(0, Math.round((maintenant.getTime() - new Date(p.since).getTime()) / 1000))
    const reste = r ? Math.max(0, r.for_s - ecoule) : 0
    return { cle: `${p.rule_id}:${p.subject}`, regle: r?.name ?? `règle n° ${p.rule_id}`, sujet: nomSujet(p.subject), depuis: delaiLisible(ecoule), reste: reste ? `déclenche dans ${delaiLisible(reste)}` : 'déclenche au prochain tour' }
  })
}

export const DUREES_SILENCE: { s: number; label: string }[] = [{ s: 3600, label: '1 h' }, { s: 4 * 3600, label: '4 h' }, { s: 86400, label: '24 h' }, { s: 3 * 86400, label: '3 jours' }, { s: 7 * 86400, label: '7 jours' }]

export function porteeSilence(s: Pick<Silence, 'rule_id' | 'service'>, regles: Regle[]): string {
  const r = s.rule_id === null ? null : (regles.find((x) => x.id === s.rule_id)?.name ?? `n° ${s.rule_id}`)
  if (r !== null && s.service) return `Règle « ${r} » pour le service ${s.service}`
  if (r !== null) return `Règle « ${r} »`
  if (s.service) return `Service ${s.service}`
  return 'Toutes les alertes'
}

export function resteAvant(iso: string, maintenant: Date = new Date()): string {
  const s = Math.round((new Date(iso).getTime() - maintenant.getTime()) / 1000)
  if (!Number.isFinite(s) || s <= 0) return 'terminé'
  if (s < 3600) return `encore ${Math.max(1, Math.round(s / 60))} min`
  if (s < 86400) { const h = Math.floor(s / 3600); const m = Math.floor((s % 3600) / 60); return `encore ${h} h${m ? ` ${String(m).padStart(2, '0')}` : ''}` }
  const j = Math.floor(s / 86400)
  return `encore ${j} ${j > 1 ? 'jours' : 'jour'}`
}

export const silencesActifs = (l: Silence[], maintenant: Date = new Date()) => l.filter((s) => s.active && new Date(s.until).getTime() > maintenant.getTime()).toSorted((a, b) => a.until.localeCompare(b.until))

export interface FormSilence { portee: PorteeSilence; rule_id: number | null; service: string; duration_s: number; reason: string }
export const formSilence = (): FormSilence => ({ portee: 'global', rule_id: null, service: '', duration_s: 3600, reason: '' })

export function validerSilence(f: FormSilence): string[] {
  const e: string[] = []
  if ((f.portee === 'rule' || f.portee === 'rule_service') && f.rule_id === null) e.push('Règle : à choisir.')
  if ((f.portee === 'service' || f.portee === 'rule_service') && !f.service.trim()) e.push('Service : à choisir.')
  if (!Number.isInteger(f.duration_s) || f.duration_s < 60 || f.duration_s > 30 * 86400) e.push('Durée : de 1 min à 30 jours.')
  if ([...f.reason.trim()].length > 200) e.push('Raison : 200 caractères au plus.')
  return e
}

export function corpsSilence(f: FormSilence): DefinitionSilence {
  const regle = f.portee === 'rule' || f.portee === 'rule_service'
  const service = f.portee === 'service' || f.portee === 'rule_service'
  return { rule_id: regle ? f.rule_id : null, service: service ? f.service.trim() || null : null, duration_s: f.duration_s, reason: f.reason.trim() || null }
}

export const silenceDeAlerte = (a: Pick<Alerte, 'rule_id' | 'service'>, duration_s: number): DefinitionSilence => ({ rule_id: a.rule_id, service: a.service, duration_s, reason: null })

export function bandeauMiseAJour(u: MiseAJour | null | undefined): { titre: string; detail: string; url: string | null } | null {
  if (!u?.available || !u.latest) return null
  return { titre: `Quai ${u.latest} est disponible`, detail: `version installée : ${u.current}`, url: u.release_url }
}

export function etatMiseAJour(u: MiseAJour | null | undefined): string {
  if (!u) return ''
  if (!u.enabled) return `Quai ${u.current} · vérification des mises à jour désactivée`
  if (u.error) return `Quai ${u.current} · dernière vérification en échec : ${u.error}`
  if (!u.checked_at) return `Quai ${u.current} · pas encore vérifiée`
  if (u.available) return `Quai ${u.current} · ${u.latest} disponible, vérifiée le ${dateHeure(u.checked_at)}`
  return `Quai ${u.current} · à jour, vérifiée le ${dateHeure(u.checked_at)}`
}

const get = <T>(p: string) => requestAt<T>(QUAI_URL, 'GET', p)
const post = <T>(p: string, b: unknown = {}) => requestAt<T>(QUAI_URL, 'POST', p, b)

export const alertesApi = {
  alertes: (statut: 'firing' | 'resolved' | 'all' = 'all', limite = 200) => get<ListeAlertes>(`/alerts?status=${statut}&limit=${limite}`),
  accuser: (id: number) => post<Alerte>(`/alerts/${id}/ack`),
  regles: () => get<{ rules: Regle[] }>('/alerts/rules'),
  creerRegle: (r: DefinitionRegle) => post<Regle>('/alerts/rules', r),
  modifierRegle: (id: number, r: DefinitionRegle) => requestAt<Regle>(QUAI_URL, 'PUT', `/alerts/rules/${id}`, r),
  supprimerRegle: (id: number) => requestAt<void>(QUAI_URL, 'DELETE', `/alerts/rules/${id}`),
  canaux: () => get<Canaux>('/alerts/channels'),
  creerCanal: (c: SaisieCanal) => post<Canal>('/alerts/channels', c),
  modifierCanal: (id: number, c: SaisieCanal) => requestAt<Canal>(QUAI_URL, 'PUT', `/alerts/channels/${id}`, c),
  supprimerCanal: (id: number) => requestAt<void>(QUAI_URL, 'DELETE', `/alerts/channels/${id}`),
  testerCanal: (id: number) => post<{ sent: boolean }>(`/alerts/channels/${id}/test`),
  silences: () => get<{ silences: Silence[] }>('/alerts/silences'),
  creerSilence: (s: DefinitionSilence) => post<Silence>('/alerts/silences', s),
  leverSilence: (id: number) => requestAt<void>(QUAI_URL, 'DELETE', `/alerts/silences/${id}`),
  miseAJour: () => get<MiseAJour>('/alerts/update'),
  verifierMiseAJour: () => post<MiseAJour>('/alerts/update/check'),
}
