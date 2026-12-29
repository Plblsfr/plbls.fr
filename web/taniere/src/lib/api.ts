import { API_URL, ApiError, api as plbls, fluxAt, requestAt } from '$plbls/lib/api'
import type { EvenementAdmin, EvenementSaisie } from '$plbls/lib/evenement'
import type { AdminBadge, AdminError, AdminLimit, AdminLimits, AdminLive, AdminLogEntry, AdminOverview, AdminStats, AdminUser, Badge, BadgeInput, ChangelogEntry, ChangelogInput, DemandeAcces, Report } from '$plbls/lib/types'

export { ApiError, fluxAt, requestAt }

const enc = encodeURIComponent
const send = <T>(methode: string, chemin: string, corps?: unknown) => requestAt<T>(API_URL, methode, chemin, corps)
const get = <T>(chemin: string) => send<T>('GET', chemin)
const post = <T>(chemin: string, corps: unknown) => send<T>('POST', chemin, corps)
const putImage = (chemin: string, image: Blob) => send<void>('PUT', chemin, image)

export const api = {
  fileBlobUrl: plbls.fileBlobUrl,
  acces: <T = void>(methode: string, chemin: string, corps?: unknown) => send<T>(methode, `/admin/acces${chemin}`, corps),
  adminLive: () => get<AdminLive>('/admin/live'),
  adminOverview: () => get<AdminOverview>('/admin/overview'),
  adminBadges: () => get<AdminBadge[]>('/admin/badges'),
  createBadge: (b: BadgeInput) => post<Badge>('/admin/badges', b),
  deleteBadge: (id: string) => send<void>('DELETE', `/admin/badges/${id}`),
  grantBadge: (id: string, pseudo: string) => send<void>('PUT', `/admin/badges/${id}/users/${enc(pseudo)}`),
  revokeBadge: (id: string, pseudo: string) => send<void>('DELETE', `/admin/badges/${id}/users/${enc(pseudo)}`),
  adminUsers: (q: string) => get<AdminUser[]>(`/admin/users?q=${enc(q)}`),
  suspendUser: (id: string, on: boolean) => send<void>(on ? 'PUT' : 'DELETE', `/admin/users/${id}/suspension`),
  adminDeleteServer: (id: string) => send<void>('DELETE', `/admin/servers/${id}`),
  adminStats: () => get<AdminStats>('/admin/stats'),
  adminLimits: () => get<AdminLimits>('/admin/limits'),
  setAdminLimit: (key: string, bytes: number) => send<AdminLimit>('PUT', `/admin/limits/${key}`, { bytes }),
  resetAdminLimit: (key: string) => send<AdminLimit>('DELETE', `/admin/limits/${key}`),
  adminLog: () => get<AdminLogEntry[]>('/admin/log'),
  adminErrors: () => get<AdminError[]>('/admin/errors'),
  adminChangelog: () => get<ChangelogEntry[]>('/admin/changelog'),
  createChangelog: (c: ChangelogInput) => post<ChangelogEntry>('/admin/changelog', c),
  updateChangelog: (id: string, c: ChangelogInput) => send<ChangelogEntry>('PUT', `/admin/changelog/${id}`, c),
  deleteChangelog: (id: string) => send<void>('DELETE', `/admin/changelog/${id}`),
  adminEvenements: () => get<EvenementAdmin[]>('/admin/events'),
  createEvenement: (e: EvenementSaisie) => post<EvenementAdmin>('/admin/events', e),
  updateEvenement: (id: string, e: EvenementSaisie) => send<EvenementAdmin>('PUT', `/admin/events/${id}`, e),
  deleteEvenement: (id: string) => send<void>('DELETE', `/admin/events/${id}`),
  botMessage: (content: string, to: string) => post<{ sent: number }>('/admin/bot/messages', { content, to }),
  adminReports: (f: Record<string, string>) => get<Report[]>(`/admin/reports?${new URLSearchParams(Object.entries(f).filter(([, v]) => v))}`),
  accessRequests: () => get<DemandeAcces[]>('/admin/acces/requests'),
  refuseAccess: (id: string) => send<void>('DELETE', `/admin/acces/requests/${enc(id)}`),
  adminReport: (id: string) => get<Report>(`/admin/reports/${id}`),
  updateReport: (id: string, r: { status: string; duplicate_of?: string; notes: string; reply?: string; message?: string }) => send<Report>('PATCH', `/admin/reports/${id}`, r),
  deleteReport: (id: string) => send<void>('DELETE', `/admin/reports/${id}`),
  updateBadge: (id: string, b: BadgeInput) => send<Badge>('PUT', `/admin/badges/${id}`, b),
  setBadgeIcon: (id: string, img: Blob) => putImage(`/admin/badges/${id}/icon`, img),
  deleteBadgeIcon: (id: string) => send<void>('DELETE', `/admin/badges/${id}/icon`),
  grantBadges: (id: string, pseudos: string[]) => post<{ granted: number; missing: string[] }>(`/admin/badges/${id}/users`, { pseudos }),
}
