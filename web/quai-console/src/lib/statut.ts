export type RaisonConsole = 'connected' | 'gateway_unreachable' | 'aegis_unreachable' | 'aegis_not_configured' | 'probing' | 'forced' | 'disabled'

export interface StatutConsole {
  open: boolean
  reason: RaisonConsole | string
  message: string
  forced_until: string | null
  checked_at: string | null
  gateway: boolean | null
  aegis: boolean | null
  token: boolean
  estompe: string | null
}

const RAISONS: Record<RaisonConsole, string> = {
  connected: 'La gateway et aegis répondent : Quai se pilote depuis Estompe.',
  gateway_unreachable: 'La gateway est injoignable : Estompe ne peut pas piloter Quai.',
  aegis_unreachable: 'Aegis est injoignable : Estompe ne peut pas piloter Quai.',
  aegis_not_configured: 'Aegis n’est pas configuré sur cet hôte : Estompe ne peut pas piloter Quai.',
  probing: 'Quai vient de démarrer et sonde la gateway et aegis.',
  forced: 'Ouverture forcée sur l’hôte (quai console ouvrir).',
  disabled: 'Console désactivée sur cet hôte (QUAI_CONSOLE_TOKEN_FILE=off).',
}

export const libelleRaison = (s: Pick<StatutConsole, 'reason' | 'message'>) => RAISONS[s.reason as RaisonConsole] ?? s.message ?? s.reason

const heure = (iso: string) => new Date(iso).toLocaleString('fr-FR', { dateStyle: 'short', timeStyle: 'short' })

export function echeance(s: Pick<StatutConsole, 'forced_until'>, maintenant = Date.now()): string | null {
  if (!s.forced_until) return null
  const t = Date.parse(s.forced_until)
  if (Number.isNaN(t) || t <= maintenant) return null
  const minutes = Math.ceil((t - maintenant) / 60_000)
  const reste = minutes < 60 ? `${minutes} min` : `${Math.floor(minutes / 60)} h${minutes % 60 ? ` ${String(minutes % 60).padStart(2, '0')}` : ''}`
  return `jusqu’au ${heure(s.forced_until)} (encore ${reste})`
}

export function urlEstompe(v: unknown): string | null {
  if (typeof v !== 'string') return null
  try {
    const u = new URL(v)
    return (u.protocol === 'https:' || u.protocol === 'http:') && u.origin === v.replace(/\/$/, '') ? u.origin : null
  } catch {
    return null
  }
}

export const etatSonde = (v: boolean | null) => (v === null ? 'non sondé' : v ? 'répond' : 'injoignable')

export function lireStatut(v: unknown): StatutConsole {
  const o = (v && typeof v === 'object' ? v : {}) as Record<string, unknown>
  const texte = (x: unknown) => (typeof x === 'string' ? x : null)
  const bool = (x: unknown) => (typeof x === 'boolean' ? x : null)
  return {
    open: o.open === true,
    reason: texte(o.reason) ?? 'disabled',
    message: texte(o.message) ?? '',
    forced_until: texte(o.forced_until),
    checked_at: texte(o.checked_at),
    gateway: bool(o.gateway),
    aegis: bool(o.aegis),
    token: o.token !== false,
    estompe: urlEstompe(o.estompe),
  }
}

export async function chargerStatut(signal?: AbortSignal): Promise<StatutConsole> {
  const r = await fetch('/console/status', { headers: { Accept: 'application/json' }, cache: 'no-store', signal: signal ?? AbortSignal.timeout(10_000) })
  if (!r.ok) throw new Error(`HTTP ${r.status}`)
  return lireStatut(await r.json())
}
