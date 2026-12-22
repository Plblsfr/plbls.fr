import type { IconName } from '@plbls/ui-svelte'
import { requestAt } from '../../lib/api'
import { config } from '../../lib/config'

export const VIGIE_URL = config.vigieUrl
export const vigieOn = () => !!VIGIE_URL

export type Etat = 'up' | 'down' | 'pending' | 'paused'
export interface Saisie {
  name: string
  group: string
  kind: 'http' | 'tcp'
  target: string
  expected_status: number | null
  expected_text: string | null
  interval_s: number
  timeout_s: number
  public: boolean
  active: boolean
}
export type Surveillance = Saisie & { id: number; state: Etat; since: string | null; latency_ms: number | null; error: string | null; checked_at: string | null }
export interface VigieMe { sub: string; name: string; email: string; permissions: { admin: boolean } }

export const ETATS: Record<Etat, { label: string; icone: IconName }> = {
  up: { label: 'En ligne', icone: 'ok' },
  down: { label: 'En panne', icone: 'alerte' },
  pending: { label: 'En attente', icone: 'horloge' },
  paused: { label: 'En pause', icone: 'pause' },
}

export const vigieApi = {
  me: () => requestAt<VigieMe>(VIGIE_URL, 'GET', '/api/me', undefined, { discret: true }),
  lister: () => requestAt<Surveillance[]>(VIGIE_URL, 'GET', '/api/monitors'),
  creer: (s: Saisie) => requestAt<Surveillance>(VIGIE_URL, 'POST', '/api/monitors', s),
  modifier: (id: number, s: Saisie) => requestAt<Surveillance>(VIGIE_URL, 'PUT', `/api/monitors/${id}`, s),
  supprimer: (id: number) => requestAt<void>(VIGIE_URL, 'DELETE', `/api/monitors/${id}`),
}
