import { bytes } from './arr'

export type ActivityUser = { sub: string; name: string }
export type ActivityTitle = { id: string; name: string }

export type ActivityStream = { id: string; user: ActivityUser; title: ActivityTitle; mode: 'direct' | 'hls'; transcode: number | null }

export type ActivityTranscode = {
  id: number
  title: ActivityTitle | null
  description: string
  copy: boolean
  height: number | null
  started_at: string | null
  from: number
  covered: number
  duration: number | null
  viewers: ActivityUser[]
  cpu: number | null
  memory: number | null
}

export type ActivityPreparation = {
  id: string
  title: ActivityTitle
  quality: string
  copy: boolean
  state: 'en_file' | 'en_cours'
  progress: number
  requested_at: string
  user: ActivityUser | null
  cpu: number | null
  memory: number | null
}

export type ActivityTasks = {
  streams: ActivityStream[]
  transcodes: ActivityTranscode[]
  preparations: ActivityPreparation[]
  limits: { transcodes: number; preparations: number; threads: number; speed: number; nice: number }
  cpu: number | null
}

export type ActivityHistoryItem = {
  id: string
  title: ActivityTitle
  quality: string
  copy: boolean
  state: 'pret' | 'echec'
  size: number | null
  error: string | null
  requested_at: string
  used_at: string
  user: ActivityUser | null
}

export type ActivityPerson = {
  sub: string
  name: string
  first_seen: string
  last_seen: string
  requests: number
  playbacks: number
  downloads: number
  active: boolean
  streams: number
}

export type ActivityUsers = { active_minutes: number; retention_days: number; items: ActivityPerson[] }

export type ActivityDisk = { name: 'medias' | 'downloads' | 'transcoding'; total: number | null; used: number | null; available: number | null }

export type ActivitySystem = {
  cpu: { percent: number | null; cores: number; load: [number, number, number] | null }
  memory: { total: number | null; available: number | null }
  container: { cpus: number | null; memory_limit: number | null; memory_used: number | null }
  disks: ActivityDisk[]
  transcoding_dir: number
}

export type Gauge = { label: string; percent: number | null; detail: string; tone: '' | 'att' | 'dgr' }

const DISQUES: Record<ActivityDisk['name'], string> = { medias: 'Médias', downloads: 'Téléchargements', transcoding: 'Transcodage' }

export const octets = (n: number | null | undefined) => (n === 0 ? '0 o' : bytes(n) || '—')

export const tone = (percent: number | null): Gauge['tone'] => (percent == null ? '' : percent >= 90 ? 'dgr' : percent >= 75 ? 'att' : '')

const part = (used: number | null, total: number | null) => (used == null || !total ? null : Math.min(100, Math.max(0, Math.round((used / total) * 100))))

export function cpuLabel(cpu: number | null | undefined): string {
  return cpu == null ? '—' : `${Math.round(cpu).toLocaleString('fr-FR')} %`
}

export function gauges(s: ActivitySystem): Gauge[] {
  const cpu = s.cpu.percent == null ? null : Math.round(s.cpu.percent)
  const charge = s.cpu.load ? ` · charge ${s.cpu.load.map((l) => l.toLocaleString('fr-FR', { maximumFractionDigits: 2 })).join(' / ')}` : ''
  const coeurs = `${s.cpu.cores} cœur${s.cpu.cores > 1 ? 's' : ''}${s.container.cpus ? ` (conteneur limité à ${s.container.cpus.toLocaleString('fr-FR', { maximumFractionDigits: 1 })})` : ''}`
  const utilisee = s.memory.total != null && s.memory.available != null ? s.memory.total - s.memory.available : null
  const conteneur = s.container.memory_used != null ? ` · conteneur ${octets(s.container.memory_used)}${s.container.memory_limit ? ` sur ${octets(s.container.memory_limit)}` : ''}` : ''
  const liste: Gauge[] = [
    { label: 'Processeur', percent: cpu, detail: `${coeurs}${charge}`, tone: tone(cpu) },
    { label: 'Mémoire', percent: part(utilisee, s.memory.total), detail: `${octets(utilisee)} sur ${octets(s.memory.total)}${conteneur}`, tone: tone(part(utilisee, s.memory.total)) },
  ]
  for (const d of s.disks) {
    const p = part(d.used, d.total)
    liste.push({ label: `Disque · ${DISQUES[d.name] ?? d.name}`, percent: p, detail: d.total == null ? 'Illisible' : `${octets(d.available)} libres sur ${octets(d.total)}`, tone: tone(p) })
  }
  return liste
}

export function coverage(t: Pick<ActivityTranscode, 'covered' | 'duration'>): number | null {
  if (!t.duration || t.duration <= 0) return null
  return Math.min(100, Math.max(0, Math.round((t.covered / t.duration) * 100)))
}

export function qualityLabel(q: string | null | undefined, copy = false): string {
  const palier = !q || q === 'original' ? 'Originale' : q
  return copy ? `${palier}, recopiée` : palier
}

export function transcodeQuality(t: Pick<ActivityTranscode, 'height' | 'copy'>): string {
  return qualityLabel(t.height ? `${t.height}p` : 'original', t.copy)
}

export function ago(iso: string | null | undefined, now = Date.now()): string {
  if (!iso) return ''
  const s = Math.max(0, Math.round((now - new Date(iso).getTime()) / 1000))
  if (s < 60) return 'à l’instant'
  const m = Math.floor(s / 60)
  if (m < 60) return `il y a ${m} min`
  const h = Math.floor(m / 60)
  if (h < 24) return `il y a ${h} h${m % 60 ? ` ${String(m % 60).padStart(2, '0')}` : ''}`
  const j = Math.floor(h / 24)
  return `il y a ${j} jour${j > 1 ? 's' : ''}`
}

export const personName = (u: ActivityUser | null | undefined) => (u ? u.name || u.sub : 'inconnu')
