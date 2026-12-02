import { fluxAt, requestAt } from '../../lib/api'
import { dateHeure, heure, QUAI_URL, taille, type MessageSse, type Tone } from './quai'

export type Plage = '1h' | '6h' | '24h' | '48h' | '7d' | '30d'
export const PLAGES: { id: Plage; label: string }[] = [{ id: '1h', label: '1 h' }, { id: '6h', label: '6 h' }, { id: '24h', label: '24 h' }, { id: '48h', label: '48 h' }, { id: '7d', label: '7 j' }, { id: '30d', label: '30 j' }]
const DUREES: Record<Plage, number> = { '1h': 3600, '6h': 6 * 3600, '24h': 86400, '48h': 2 * 86400, '7d': 7 * 86400, '30d': 30 * 86400 }
export const dureePlage = (p: Plage) => DUREES[p] ?? 3600

export interface Point { t: number; avg: number; max: number }
export type Series = Record<string, Point[]>
export interface Occupation { total: number; used: number; percent: number }
export interface Disque { mount: string; total: number; used: number; available: number; percent: number }
export interface Reseau { rx_bytes: number; tx_bytes: number; rx_bytes_per_s: number | null; tx_bytes_per_s: number | null }
export interface Bloc { read_bytes: number; write_bytes: number; read_bytes_per_s: number | null; write_bytes_per_s: number | null }
export interface InstantHote { at: string; cpu_percent: number | null; cpus: number; load: [number, number, number]; memory: Occupation; swap: Occupation; disks: Disque[]; network: Reseau }
export type GenreSurveillance = 'oom' | 'restart' | 'threshold' | 'recovered' | 'probe_down' | 'probe_up' | 'certificate_expiring'
export interface EvenementSurveillance { at: string; kind: GenreSurveillance; target: string; container: string | null; metric: string | null; value: number | null; threshold: number | null; message: string }
export interface Seuils { cpu_percent: number; memory_percent: number; disk_percent: number }
export interface MetriquesHote { range: Plage; step: number; current: InstantHote | null; series: Series; events: EvenementSurveillance[]; recent_events?: EvenementSurveillance[]; thresholds: Seuils }
export interface InstantConteneur { id: string; name: string; origin: 'quai' | 'legacy'; cpu_percent: number | null; memory_used: number; memory_limit: number; network: Reseau; block_io: Bloc }
export interface InstantService { at: string; running: number; restart_count: number; cpu_percent: number | null; memory_used: number; memory_limit: number; network: Reseau; block_io: Bloc; containers: InstantConteneur[] }
export interface MetriquesService { service: string; range: Plage; step: number; current: InstantService | null; series: Series }
export type StatutSante = 'running' | 'starting' | 'unhealthy' | 'restarting' | 'stopped' | 'missing'
export interface ConteneurSante { id: string; name: string; origin: 'quai' | 'legacy'; state: string; health: string | null; restart_count: number; oom_killed: boolean; exit_code: number | null; started_at: string | null; finished_at: string | null }
export interface SanteService { service: string; status: StatutSante; restart_count: number; oom_killed: boolean; last_exit_code: number | null; last_oom_at: string | null; last_restart_at: string | null; containers: ConteneurSante[]; events: EvenementSurveillance[] }

export type Niveau = 'trace' | 'debug' | 'info' | 'warn' | 'error'
export interface LigneLog { id: number; t: string; container: string; stream: 'stdout' | 'stderr'; level?: Niveau; message: string; fields?: Record<string, unknown>; raw: string }
export interface RetentionLogs { max_lines: number; days: number; custom: boolean }
export interface PageLogs { service: string; lines: LigneLog[]; next: string | null; retention: RetentionLogs }
export interface FiltresLogs { q: string; level: Niveau | ''; container: string; since?: string }

export type MethodeSonde = 'GET' | 'HEAD'
export interface DefinitionSonde { url: string; method: MethodeSonde; expected_status: string; timeout_ms: number; interval_s: number; keyword: string | null; failures_before_down: number; enabled: boolean; service: string | null }
export interface Sonde extends DefinitionSonde { id: number; status: 'unknown' | 'up' | 'down'; consecutive_failures: number; last_check_at: string | null; certificate_expires_at: string | null; certificate_days_left: number | null; uptime: { '24h': number | null; '7d': number | null; '30d': number | null }; last_duration_ms?: number | null; created_at: string; updated_at: string }
export interface ControleSonde { at: string; ok: boolean; status_code: number | null; duration_ms: number; error: string | null }
export interface HeureSonde { start: string; checks: number; ok: number; avg_duration_ms: number }
export interface DetailSonde extends Sonde { history: ControleSonde[]; hourly: HeureSonde[]; certificate_alert_days: number }

export const debit = (v: number | null | undefined) => (v === null || v === undefined || !Number.isFinite(v) ? '—' : `${taille(v)}/s`)

export function pourcent(v: number | null | undefined): string {
  if (v === null || v === undefined || !Number.isFinite(v)) return '—'
  return `${v.toLocaleString('fr-FR', { maximumFractionDigits: v !== 0 && Math.abs(v) < 10 ? 1 : 0 })} %`
}

export function disponibilite(v: number | null | undefined): string {
  if (v === null || v === undefined || !Number.isFinite(v)) return '—'
  return `${v.toLocaleString('fr-FR', { maximumFractionDigits: v >= 100 ? 0 : 2 })} %`
}

export const toneDisponibilite = (v: number | null | undefined): Tone => (v === null || v === undefined ? '' : v >= 99.5 ? 'ok' : v >= 95 ? 'att' : 'dgr')

export function toneSeuil(v: number | null | undefined, seuil: number | null | undefined): Tone {
  if (v === null || v === undefined || !seuil) return ''
  return v >= seuil ? 'dgr' : v >= seuil * 0.85 ? 'att' : ''
}

export const charge = (v: number | null | undefined) => (v === null || v === undefined || !Number.isFinite(v) ? '—' : v.toLocaleString('fr-FR', { minimumFractionDigits: 2, maximumFractionDigits: 2 }))

export function latence(ms: number | null | undefined): string {
  if (ms === null || ms === undefined || !Number.isFinite(ms)) return '—'
  return ms < 1000 ? `${Math.round(ms)} ms` : `${(ms / 1000).toLocaleString('fr-FR', { maximumFractionDigits: 1 })} s`
}

const PAS = [1, 2, 2.5, 5, 10]
export function echelle(max: number, graduations = 4): { max: number; pas: number; valeurs: number[] } {
  const m = Number.isFinite(max) && max > 0 ? max : 1
  const brut = m / graduations
  const puissance = 10 ** Math.floor(Math.log10(brut))
  const pas = (PAS.find((p) => p * puissance >= brut) ?? 10) * puissance
  const haut = Math.ceil(m / pas - 1e-9) * pas
  const valeurs: number[] = []
  for (let v = 0; v <= haut + pas / 2; v += pas) valeurs.push(Number(v.toPrecision(12)))
  return { max: haut, pas, valeurs }
}

export function graduationsTemps(debut: number, fin: number, n = 4): number[] {
  if (!(fin > debut)) return [debut]
  return Array.from({ length: n + 1 }, (_, i) => Math.round(debut + ((fin - debut) * i) / n))
}

export function etiquetteTemps(t: number, duree: number): string {
  const d = new Date(t * 1000)
  if (duree > 2 * 86400) return d.toLocaleDateString('fr-FR', { day: 'numeric', month: 'short' })
  if (duree > 12 * 3600) return `${d.toLocaleDateString('fr-FR', { day: 'numeric', month: 'short' })} ${d.toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })}`
  return d.toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })
}

export interface Cadre { debut: number; fin: number; max: number; largeur: number; hauteur: number; pas: number }
export const abscisse = (t: number, c: Cadre) => (c.fin > c.debut ? ((t - c.debut) / (c.fin - c.debut)) * c.largeur : 0)
export const ordonnee = (v: number, c: Cadre) => c.hauteur - (c.max > 0 ? Math.min(Math.max(v / c.max, 0), 1) : 0) * c.hauteur

export function trace(points: { t: number; v: number }[], c: Cadre): string {
  const ecart = Math.max(c.pas, 1) * 2.5
  let d = ''
  let precedent: number | null = null
  for (const p of points) {
    if (!Number.isFinite(p.v)) { precedent = null; continue }
    const x = abscisse(p.t, c).toFixed(1)
    const y = ordonnee(p.v, c).toFixed(1)
    d += `${precedent === null || p.t - precedent > ecart ? 'M' : 'L'}${x},${y}`
    precedent = p.t
  }
  return d
}

export function plusProche<T extends { t: number }>(points: T[], t: number): T | null {
  let meilleur: T | null = null
  for (const p of points) if (!meilleur || Math.abs(p.t - t) < Math.abs(meilleur.t - t)) meilleur = p
  return meilleur
}

export const valeurs = (s: Point[] | undefined) => (s ?? []).map((p) => ({ t: p.t, v: p.avg, max: p.max }))
export const maxSerie = (s: Point[] | undefined) => (s ?? []).reduce((m, p) => Math.max(m, p.max, p.avg), 0)

export function resumeSerie(s: Point[] | undefined, format: (v: number) => string): string {
  if (!s?.length) return 'aucune donnée sur la période'
  const moy = s.reduce((a, p) => a + p.avg, 0) / s.length
  return `moyenne ${format(moy)}, maximum ${format(maxSerie(s))}`
}

const SANTE: Record<StatutSante, { label: string; tone: Tone }> = {
  running: { label: 'En marche', tone: 'ok' },
  starting: { label: 'Démarrage', tone: 'att' },
  unhealthy: { label: 'Santé en échec', tone: 'dgr' },
  restarting: { label: 'Redémarre', tone: 'dgr' },
  stopped: { label: 'Arrêté', tone: '' },
  missing: { label: 'Sans conteneur', tone: 'dgr' },
}
export const santeInfo = (s: StatutSante) => SANTE[s] ?? { label: s, tone: '' as Tone }
export const nomOrigine = (o: 'quai' | 'legacy') => (o === 'legacy' ? 'Dokploy' : 'Quai')

export function cibleEvenement(target: string): { label: string; service: string | null; sonde: number | null } {
  if (target === 'host') return { label: 'Hôte', service: null, sonde: null }
  if (target.startsWith('service:')) return { label: target.slice(8), service: target.slice(8), sonde: null }
  if (target.startsWith('probe:')) {
    const id = Number(target.slice(6))
    return { label: 'Sonde', service: null, sonde: Number.isInteger(id) ? id : null }
  }
  return { label: target, service: null, sonde: null }
}

function nomMesure(m: string | null): string {
  if (!m) return ''
  if (m === 'cpu') return 'CPU'
  if (m === 'memory') return 'mémoire'
  if (m.startsWith('disk:')) return `disque ${m.slice(5)}`
  return m
}

export function libelleEvenement(e: EvenementSurveillance): { titre: string; tone: Tone } {
  switch (e.kind) {
    case 'oom': return { titre: `Arrêt faute de mémoire${e.container ? ` (${e.container})` : ''}`, tone: 'dgr' }
    case 'restart': return { titre: `Redémarrage${e.container ? ` de ${e.container}` : ''}${e.value !== null ? ` (${e.value} depuis la création)` : ''}`, tone: 'att' }
    case 'threshold': return { titre: `${nomMesure(e.metric) || 'Mesure'} au-dessus du seuil${e.threshold !== null ? ` de ${pourcent(e.threshold)}` : ''}${e.value !== null ? ` : ${pourcent(e.value)}` : ''}`, tone: 'att' }
    case 'recovered': return { titre: `${nomMesure(e.metric) || 'Mesure'} revenu sous le seuil`, tone: 'ok' }
    case 'probe_down': return { titre: 'Sonde en panne', tone: 'dgr' }
    case 'probe_up': return { titre: 'Sonde de nouveau disponible', tone: 'ok' }
    case 'certificate_expiring': return { titre: `Certificat bientôt expiré${e.value !== null ? ` (${e.value} j)` : ''}`, tone: 'att' }
    default: return { titre: e.message || String(e.kind), tone: '' }
  }
}

const RANGS: Record<Niveau, number> = { trace: 0, debug: 1, info: 2, warn: 3, error: 4 }
export const NIVEAUX: Niveau[] = ['trace', 'debug', 'info', 'warn', 'error']
export const rangNiveau = (n: string | undefined) => (n && n in RANGS ? RANGS[n as Niveau] : -1)
const TONS_NIVEAU: Record<Niveau, Tone> = { trace: '', debug: '', info: 'info', warn: 'att', error: 'dgr' }
export const toneNiveau = (n: Niveau | undefined): Tone => (n ? (TONS_NIVEAU[n] ?? '') : '')

export function passeFiltres(l: LigneLog, f: FiltresLogs): boolean {
  if (f.level && rangNiveau(l.level) < rangNiveau(f.level)) return false
  if (f.container && l.container !== f.container) return false
  const q = f.q.trim().toLocaleLowerCase('fr')
  return !q || l.raw.toLocaleLowerCase('fr').includes(q) || l.message.toLocaleLowerCase('fr').includes(q)
}

export function requeteLogs(f: FiltresLogs, extra: Record<string, string | number | undefined> = {}): string {
  const p = new URLSearchParams()
  const q = f.q.trim()
  if (q) p.set('q', q.slice(0, 200))
  if (f.level) p.set('level', f.level)
  if (f.container) p.set('container', f.container)
  if (f.since) p.set('since', f.since)
  for (const [k, v] of Object.entries(extra)) if (v !== undefined && v !== '') p.set(k, String(v))
  const s = p.toString()
  return s ? `?${s}` : ''
}

export type MessageLogs = { genre: 'line'; ligne: LigneLog } | { genre: 'dropped'; count: number }
export function analyserSseLogs(m: MessageSse): MessageLogs | null {
  let v: unknown
  try { v = JSON.parse(m.data) } catch { return null }
  if (!v || typeof v !== 'object') return null
  if (m.event === 'dropped') {
    const n = Number((v as { count?: unknown }).count)
    return Number.isFinite(n) && n > 0 ? { genre: 'dropped', count: n } : null
  }
  if (m.event !== 'line') return null
  const l = v as LigneLog
  return typeof l.id === 'number' && typeof l.raw === 'string' ? { genre: 'line', ligne: { ...l, message: typeof l.message === 'string' ? l.message : l.raw } } : null
}

export function fusionnerLignes(avant: LigneLog[], nouvelles: LigneLog[], max: number): LigneLog[] {
  if (!nouvelles.length) return avant
  const vus = new Set(avant.map((l) => l.id))
  const ajout: LigneLog[] = []
  for (const l of nouvelles) if (!vus.has(l.id)) { vus.add(l.id); ajout.push(l) }
  if (!ajout.length) return avant
  const tout = [...avant, ...ajout]
  return tout.length > max ? tout.slice(tout.length - max) : tout
}

export const champsLisibles = (f: Record<string, unknown> | undefined) => (f && Object.keys(f).length ? JSON.stringify(f, null, 2) : '')
export const heureLog = (t: string) => heure(t, true)

export const nomRetention = (r: RetentionLogs) => `${r.max_lines.toLocaleString('fr-FR')} lignes, ${r.days} ${r.days > 1 ? 'jours' : 'jour'}${r.custom ? '' : ' (réglage global)'}`

export function validerRetention(lignes: number | null, jours: number | null): string[] {
  const e: string[] = []
  if (lignes !== null && (!Number.isInteger(lignes) || lignes < 1000 || lignes > 1_000_000)) e.push('Lignes : de 1 000 à 1 000 000.')
  if (jours !== null && (!Number.isInteger(jours) || jours < 1 || jours > 90)) e.push('Jours : de 1 à 90.')
  return e
}

const ETATS_SONDE: Record<Sonde['status'], { label: string; tone: Tone }> = { up: { label: 'Disponible', tone: 'ok' }, down: { label: 'En panne', tone: 'dgr' }, unknown: { label: 'Pas encore vérifiée', tone: '' } }
export const etatSonde = (s: Pick<Sonde, 'status' | 'enabled'>): { label: string; tone: Tone } => (!s.enabled ? { label: 'Désactivée', tone: '' } : ETATS_SONDE[s.status] ?? { label: s.status, tone: '' })

export function toneCertificat(jours: number | null | undefined, alerte = 14): Tone {
  if (jours === null || jours === undefined) return ''
  return jours <= 0 ? 'dgr' : jours <= alerte ? 'att' : 'ok'
}
export const certificat = (jours: number | null | undefined) => (jours === null || jours === undefined ? '—' : jours <= 0 ? 'expiré' : `${jours} j`)

export function hoteUrl(url: string): string {
  try { return new URL(url).hostname.toLowerCase() } catch { return '' }
}

export function sondeDuDomaine(sondes: Sonde[], domaine: string): Sonde | null {
  const d = domaine.toLowerCase()
  const memes = sondes.filter((s) => hoteUrl(s.url) === d)
  return memes.find((s) => new URL(s.url).pathname === '/') ?? memes[0] ?? null
}

export function resumeSondes(sondes: Sonde[]): { total: number; enPanne: number; moyenne: number | null; certificats: number; tone: Tone } {
  const actives = sondes.filter((s) => s.enabled)
  const mesures = actives.map((s) => s.uptime['24h']).filter((v): v is number => v !== null)
  const enPanne = actives.filter((s) => s.status === 'down').length
  const certificats = actives.filter((s) => s.certificate_days_left !== null && s.certificate_days_left <= 14).length
  const moyenne = mesures.length ? Math.round((mesures.reduce((a, b) => a + b, 0) / mesures.length) * 100) / 100 : null
  return { total: actives.length, enPanne, moyenne, certificats, tone: enPanne ? 'dgr' : certificats ? 'att' : actives.length ? 'ok' : '' }
}

export interface BarreDisponibilite { debut: string; label: string; part: number | null; tone: Tone }
export function barresDisponibilite(heures: HeureSonde[], n: number, maintenant: number = Date.now()): BarreDisponibilite[] {
  const fin = Math.floor(maintenant / 3_600_000) * 3_600_000
  const parHeure = new Map(heures.map((h) => [Math.floor(new Date(h.start).getTime() / 3_600_000) * 3_600_000, h]))
  return Array.from({ length: n }, (_, i) => {
    const debut = fin - (n - 1 - i) * 3_600_000
    const h = parHeure.get(debut)
    const part = h?.checks ? Math.round((h.ok / h.checks) * 10_000) / 100 : null
    const iso = new Date(debut).toISOString()
    return { debut: iso, label: `${dateHeure(iso)} : ${part === null ? 'aucun contrôle' : `${disponibilite(part)} (${h?.ok}/${h?.checks})`}`, part, tone: toneDisponibilite(part) }
  })
}

export interface FormSonde { url: string; method: MethodeSonde; expected_status: string; timeout_s: number; interval_s: number; keyword: string; failures_before_down: number; enabled: boolean; service: string }
export const formSonde = (s?: DefinitionSonde | null): FormSonde => ({
  url: s?.url ?? 'https://', method: s?.method ?? 'GET', expected_status: s?.expected_status ?? '2xx,3xx', timeout_s: (s?.timeout_ms ?? 10_000) / 1000, interval_s: s?.interval_s ?? 60,
  keyword: s?.keyword ?? '', failures_before_down: s?.failures_before_down ?? 3, enabled: s?.enabled ?? true, service: s?.service ?? '',
})

export function validerSonde(f: FormSonde): string[] {
  const e: string[] = []
  let u: URL | null = null
  try { u = new URL(f.url.trim()) } catch { u = null }
  if (u?.protocol !== 'https:' || !u.hostname.includes('.') || /^[\d.]+$/.test(u.hostname) || u.hostname.startsWith('[') || (u.port && u.port !== '443') || u.username || u.password) e.push('URL : https et nom de domaine public, sans port ni identifiants.')
  if (!/^\s*([1-5](\d\d|xx))(\s*,\s*[1-5](\d\d|xx))*\s*$/.test(f.expected_status)) e.push('Codes attendus : 200, 2xx… séparés par des virgules.')
  if (!Number.isInteger(f.interval_s) || f.interval_s < 30 || f.interval_s > 86400) e.push('Intervalle : de 30 s à 24 h.')
  if (!Number.isFinite(f.timeout_s) || f.timeout_s < 1 || f.timeout_s > 30) e.push('Délai : de 1 à 30 s.')
  else if (f.timeout_s >= f.interval_s) e.push('Le délai doit rester sous l’intervalle.')
  if (!Number.isInteger(f.failures_before_down) || f.failures_before_down < 1 || f.failures_before_down > 20) e.push('Échecs avant panne : de 1 à 20.')
  if (f.keyword.trim() && f.method === 'HEAD') e.push('Le mot-clé demande la méthode GET.')
  return e
}

export const corpsSonde = (f: FormSonde): DefinitionSonde => ({
  url: f.url.trim(), method: f.method, expected_status: f.expected_status.replace(/\s+/g, ''), timeout_ms: Math.round(f.timeout_s * 1000), interval_s: f.interval_s,
  keyword: f.method === 'GET' && f.keyword.trim() ? f.keyword : null, failures_before_down: f.failures_before_down, enabled: f.enabled, service: f.service.trim() || null,
})

export const DEPUIS: { id: string; label: string }[] = [{ id: '15m', label: '15 min' }, { id: '1h', label: '1 h' }, { id: '6h', label: '6 h' }, { id: '24h', label: '24 h' }, { id: '7d', label: '7 j' }]

export function rafraichirTantQueVisible(fn: () => void, ms: number): () => void {
  let t: ReturnType<typeof setInterval> | null = null
  const demarrer = () => { if (!t) t = setInterval(fn, ms) }
  const arreter = () => { if (t) { clearInterval(t); t = null } }
  const changer = () => { if (document.visibilityState === 'visible') { fn(); demarrer() } else arreter() }
  if (document.visibilityState === 'visible') demarrer()
  document.addEventListener('visibilitychange', changer)
  return () => { arreter(); document.removeEventListener('visibilitychange', changer) }
}

const enc = encodeURIComponent
const get = <T>(p: string) => requestAt<T>(QUAI_URL, 'GET', p)

export const surveillanceApi = {
  hote: (plage: Plage = '1h') => get<MetriquesHote>(`/metrics/host?range=${plage}`),
  metriques: (nom: string, plage: Plage) => get<MetriquesService>(`/services/${enc(nom)}/metrics?range=${plage}`),
  sante: (nom: string) => get<SanteService>(`/services/${enc(nom)}/health`),
  logs: (nom: string, f: FiltresLogs, avant?: string) => get<PageLogs>(`/services/${enc(nom)}/logs${requeteLogs(f, { limit: 200, before: avant })}`),
  fluxLogs: (nom: string, f: FiltresLogs, signal: AbortSignal) => fluxAt(QUAI_URL, `/services/${enc(nom)}/logs/stream${requeteLogs({ ...f, since: undefined }, { tail: 200 })}`, signal),
  retention: (nom: string, max_lines: number | null, days: number | null) => requestAt<{ service: string; retention: RetentionLogs }>(QUAI_URL, 'PUT', `/services/${enc(nom)}/logs/retention`, { max_lines, days }),
  sondes: () => get<{ probes: Sonde[] }>('/probes'),
  sonde: (id: number) => get<DetailSonde>(`/probes/${id}?limit=3000`),
  creerSonde: (d: DefinitionSonde) => requestAt<Sonde>(QUAI_URL, 'POST', '/probes', d),
  modifierSonde: (id: number, d: DefinitionSonde) => requestAt<Sonde>(QUAI_URL, 'PUT', `/probes/${id}`, d),
  supprimerSonde: (id: number) => requestAt<void>(QUAI_URL, 'DELETE', `/probes/${id}`),
  sondesDesRoutes: () => requestAt<{ created: Sonde[] }>(QUAI_URL, 'POST', '/probes/from-routes', {}),
}
