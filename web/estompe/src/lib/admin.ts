import type { Capacites, Me } from './types'

export type Right = 'access' | 'admin' | 'acces' | 'users' | 'vigie'

export const ADMIN_SECTIONS = [
  { id: 'users', label: 'utilisateurs', icon: 'users', right: 'admin', cap: 'estompe:admin.users' },
  { id: 'servers', label: 'serveurs', icon: 'monitor', right: 'admin', cap: 'estompe:admin.view' },
  { id: 'badges', label: 'badges', icon: 'pin', right: 'admin', cap: 'estompe:admin.badges' },
  { id: 'reports', label: 'signalements', icon: 'flag', right: 'admin', cap: 'estompe:admin.reports' },
  { id: 'nouveautes', label: 'nouveautés', icon: 'etincelle', right: 'admin', cap: 'estompe:admin.changelog' },
  { id: 'evenements', label: 'évènements', icon: 'etoile', right: 'admin', cap: 'estompe:admin.events' },
  { id: 'limites', label: 'limites de stockage', icon: 'boite', right: 'admin', cap: 'estompe:admin.limits' },
  { id: 'bot', label: 'bot', icon: 'mail', right: 'admin', cap: 'estompe:admin.bot' },
  { id: 'stats', label: 'statistiques', icon: 'chart', right: 'admin', cap: 'estompe:admin.view' },
  { id: 'logs', label: 'logs', icon: 'file', right: 'admin', cap: 'estompe:admin.logs' },
  { id: 'composants', label: 'composants', icon: 'grid', right: 'admin', cap: 'estompe:admin.components' },
  { id: 'vigie', label: 'surveillances', icon: 'cible', right: 'vigie' },
  { id: 'acces', label: 'accès', icon: 'cadenas', right: 'acces' },
] as const satisfies readonly { id: string; label: string; icon: string; right: Right; cap?: string }[]
export type AdminSection = (typeof ADMIN_SECTIONS)[number]['id']
type Section = (typeof ADMIN_SECTIONS)[number]

export const rightsOf = (me: Me): Right[] =>
  me.rights ?? [...(me.allowed ? (['access'] as const) : []), ...(me.admin ? (['admin'] as const) : [])]

export const autorise = (caps: Capacites | null | undefined, nom: string, ressource = '*'): boolean => {
  if (!caps) return true
  const c = caps[nom]
  if (!c || c.deny.includes('*') || c.deny.includes(ressource)) return false
  return c.allow.includes('*') || c.allow.includes(ressource)
}

export const adminSections = (rights: readonly Right[], caps: Capacites | null = null): Section[] =>
  ADMIN_SECTIONS.filter((s) => rights.includes(s.right) && (!('cap' in s) || autorise(caps, s.cap)))

export const adminSection = (id: string | undefined, sections: readonly Section[]): AdminSection | undefined =>
  (sections.find((s) => s.id === id) ?? sections[0])?.id
