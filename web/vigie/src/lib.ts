import type { IconName } from '@plbls/ui-svelte'

export type Etat = 'up' | 'down' | 'pending' | 'paused'
export type Jour = { date: string; total: number; ok: number; latency_ms: number | null }
export type Service = { id: number; name: string; group: string; state: Etat; since: string | null; latency_ms: number | null; days: Jour[] }
export type Incident = { id: number; monitor_id: number; name: string; started_at: string; ended_at: string | null }
export type Statut = { today: string; updated_at: string; monitors: Service[]; incidents: Incident[] }
export type Saisie = {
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
export type Moi = { name: string; email: string; permissions: { admin: boolean } }

export const JOURS = 90

export const ETATS: Record<Etat, { label: string; icone: IconName }> = {
  up: { label: 'En ligne', icone: 'ok' },
  down: { label: 'En panne', icone: 'alerte' },
  pending: { label: 'En attente', icone: 'horloge' },
  paused: { label: 'En pause', icone: 'pause' },
}

export class ErreurApi extends Error {
  constructor(public statut: number, message: string) {
    super(message)
  }
}

export async function api<T>(chemin: string, methode = 'GET', corps?: unknown): Promise<T> {
  const r = await fetch(`/api${chemin}`, {
    method: methode,
    headers: corps === undefined ? undefined : { 'Content-Type': 'application/json' },
    body: corps === undefined ? undefined : JSON.stringify(corps),
  }).catch(() => {
    throw new ErreurApi(0, 'Serveur injoignable')
  })
  if (r.ok) return r.status === 204 ? (undefined as T) : r.json()
  const e = await r.json().catch(() => null)
  throw new ErreurApi(r.status, e?.message ?? `Erreur ${r.status}`)
}

export function calendrier(aujourdhui: string, jours: Jour[]): Jour[] {
  const connus = new Map(jours.map((j) => [j.date, j]))
  const fin = Date.parse(`${aujourdhui}T00:00:00Z`)
  return Array.from({ length: JOURS }, (_, i) => {
    const date = new Date(fin - (JOURS - 1 - i) * 86_400_000).toISOString().slice(0, 10)
    return connus.get(date) ?? { date, total: 0, ok: 0, latency_ms: null }
  })
}

export function disponibilite(jours: Pick<Jour, 'total' | 'ok'>[]): string {
  const total = jours.reduce((s, j) => s + j.total, 0)
  if (!total) return '–'
  const ok = jours.reduce((s, j) => s + j.ok, 0)
  return `${(Math.floor((ok * 10_000) / total) / 100).toLocaleString('fr-FR')} %`
}

export function dureeTexte(ms: number): string {
  const minutes = Math.floor(ms / 60_000)
  if (minutes < 1) return 'moins d’une minute'
  if (minutes < 60) return `${minutes} min`
  const heures = Math.floor(minutes / 60)
  if (heures < 24) return minutes % 60 ? `${heures} h ${minutes % 60} min` : `${heures} h`
  const jours = Math.floor(heures / 24)
  return heures % 24 ? `${jours} j ${heures % 24} h` : `${jours} j`
}

export const depuis = (debut: string, fin: string | number = Date.now()) => dureeTexte(new Date(fin).getTime() - Date.parse(debut))

export const quand = (date: string) => new Date(date).toLocaleString('fr-FR', { weekday: 'short', day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' })

export function parGroupe<T extends { group: string }>(liste: T[]): { nom: string; liste: T[] }[] {
  const groupes = new Map<string, T[]>()
  for (const s of liste) groupes.set(s.group, [...(groupes.get(s.group) ?? []), s])
  return [...groupes].map(([nom, l]) => ({ nom, liste: l }))
}
