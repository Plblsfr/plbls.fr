import { requestAt } from '../../lib/api'

const URL = '/api/sentinelle'
export type Periode = '24h' | '7d'
export interface Anomalie { id: number; rule: string; subject: string; account: boolean; title: string; detail: string; since: string; last: string; count: number; once: boolean; active: boolean }
export interface Faille { id: string; package: string; version: string; fixed: string; severity: 'CRITICAL' | 'HIGH'; title: string; since: string; elements: string[] }
export interface Failles { elements: { name: string; at: string; stale: boolean }[]; flaws: Faille[] }
export interface ServiceVu { source: string; requests: number; errors: number; refused: number; p95_ms: number | null; last: string }
export interface Apercu {
  period: Periode
  step: number
  anomalies: Anomalie[]
  services: ServiceVu[]
  points: { at: string; errors: number; refused: number }[]
  errors: { source: string; text: string; count: number; last: string }[]
}
export interface Ligne {
  id: number
  at: string
  source: string
  level: string
  target: string
  message: string
  request: string | null
  method: string | null
  path: string | null
  route: string | null
  status: number | null
  duration_ms: number | null
  ip: string | null
  agent: string | null
  user: string | null
  details: Record<string, unknown> | null
  seen: { before: number; since: string } | null
  ended_at: string | null
}
export interface PageLignes { more: boolean; logs: Ligne[]; retention: { routine_days: number; days: number } }
export type Filtres = Partial<Record<'source' | 'level' | 'kind' | 'q' | 'ip' | 'user' | 'request' | 'during' | 'before', string>>

export interface Banni { ip: string; reason: string; by: string; at: string; removing: boolean; applied: boolean; vps: boolean; error: string }

const requete = (f: Filtres) => new URLSearchParams(Object.entries(f).filter(([, v]) => v)).toString()

export const sentinelleApi = {
  apercu: (periode: Periode) => requestAt<Apercu>(URL, 'GET', `/overview?period=${periode}`),
  failles: () => requestAt<Failles>(URL, 'GET', '/flaws'),
  bannis: () => requestAt<{ bans: Banni[] }>(URL, 'GET', '/bans'),
  bannir: (ip: string, reason: string, force = false) => requestAt<{ bans: Banni[] }>(URL, 'POST', '/bans', { ip, reason, force }),
  debannir: (ip: string) => requestAt<void>(URL, 'DELETE', `/bans?${new URLSearchParams({ ip })}`),
  journal: (f: Filtres) => requestAt<PageLignes>(URL, 'GET', `/logs?${requete(f)}`),
}
