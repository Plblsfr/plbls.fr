import { ApiError, fluxAt, imageAt, requestAt } from '$apps/estompe/lib/api'
import type { Report } from '$apps/estompe/lib/types'

export { ApiError, fluxAt, imageAt, requestAt }

const enc = encodeURIComponent
const send = <T>(methode: string, chemin: string, corps?: unknown) => requestAt<T>('', methode, chemin, corps)

export const api = {
  acces: <T = void>(methode: string, chemin: string, corps?: unknown) => send<T>(methode, `/api/aegis/v1/admin${chemin}`, corps),
  signalements: (f: Record<string, string>) => send<Report[]>('GET', `/api/admin/signalements?${new URLSearchParams(Object.entries(f).filter(([, v]) => v))}`),
  signalement: (id: string) => send<Report>('GET', `/api/admin/signalements/${enc(id)}`),
  changerSignalement: (id: string, r: { status: string; duplicate_of?: string; notes: string; reply?: string }) => send<Report>('PATCH', `/api/admin/signalements/${enc(id)}`, r),
  supprimerSignalement: (id: string) => send<void>('DELETE', `/api/admin/signalements/${enc(id)}`),
  capture: (id: string) => imageAt('', `/api/admin/captures/${enc(id)}`),
}
