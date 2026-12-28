import { requestAt } from '../../lib/api'
import { config } from '../../lib/config'

const URL = config.sentinelleUrl
export const sentinelleOn = () => !!URL
export interface SentinelleMe { sub: string; name: string; email: string; permissions: { admin: boolean } }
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
}
export interface PageLignes { more: boolean; logs: Ligne[] }
export type Filtres = Partial<Record<'source' | 'level' | 'kind' | 'q' | 'ip' | 'user' | 'request' | 'before', string>>

const requete = (f: Filtres) => new URLSearchParams(Object.entries(f).filter(([, v]) => v)).toString()

export const sentinelleApi = {
  me: () => requestAt<SentinelleMe>(URL, 'GET', '/me', undefined, { discret: true }),
  apercu: (periode: Periode) => requestAt<Apercu>(URL, 'GET', `/overview?period=${periode}`),
  failles: () => requestAt<Failles>(URL, 'GET', '/flaws'),
  journal: (f: Filtres) => requestAt<PageLignes>(URL, 'GET', `/logs?${requete(f)}`),
}
