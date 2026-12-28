import type { Capacites, Me } from './types'

export type Right = 'access' | 'admin' | 'acces' | 'users' | 'vigie' | 'grenier' | 'sentinelle'

export const ADMIN_SECTIONS = [
  { id: 'atraiter', label: 'à traiter', icon: 'alerte', groupe: 'À traiter', right: null },
  { id: 'reports', label: 'signalements', icon: 'flag', groupe: 'À traiter', right: 'admin', cap: 'estompe:admin.reports' },
  { id: 'users', label: 'utilisateurs', icon: 'users', groupe: 'Personnes', right: 'admin', cap: 'estompe:admin.users' },
  { id: 'acces', label: 'accès', icon: 'cadenas', groupe: 'Personnes', right: 'acces' },
  { id: 'badges', label: 'badges', icon: 'pin', groupe: 'Personnes', right: 'admin', cap: 'estompe:admin.badges' },
  { id: 'servers', label: 'serveurs', icon: 'monitor', groupe: 'Contenu', right: 'admin', cap: 'estompe:admin.view' },
  { id: 'nouveautes', label: 'nouveautés', icon: 'etincelle', groupe: 'Contenu', right: 'admin', cap: 'estompe:admin.changelog' },
  { id: 'evenements', label: 'évènements', icon: 'etoile', groupe: 'Contenu', right: 'admin', cap: 'estompe:admin.events' },
  { id: 'bot', label: 'écrire aux gens', icon: 'mail', groupe: 'Contenu', right: 'admin', cap: 'estompe:admin.bot' },
  { id: 'vigie', label: 'surveillances', icon: 'cible', groupe: 'Technique', right: 'vigie' },
  { id: 'grenier', label: 'NAS', icon: 'boite', groupe: 'Technique', right: 'grenier' },
  { id: 'sentinelle', label: 'sécurité', icon: 'bouclier', groupe: 'Technique', right: 'sentinelle' },
  { id: 'stats', label: 'statistiques', icon: 'chart', groupe: 'Technique', right: 'admin', cap: 'estompe:admin.view' },
  { id: 'limites', label: 'limites', icon: 'boite', groupe: 'Technique', right: 'admin', cap: 'estompe:admin.limits' },
  { id: 'logs', label: 'journal', icon: 'file', groupe: 'Technique', right: 'admin', cap: 'estompe:admin.logs' },
  { id: 'composants', label: 'composants', icon: 'grid', groupe: 'Technique', right: 'admin', cap: 'estompe:admin.components' },
] as const satisfies readonly { id: string; label: string; icon: string; groupe: string; right: Right | null; cap?: string }[]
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

export const adminSections = (rights: readonly Right[], caps: Capacites | null = null): Section[] => {
  const permises = ADMIN_SECTIONS.filter((s) => s.right !== null && rights.includes(s.right) && (!('cap' in s) || autorise(caps, s.cap)))
  return permises.length ? [ADMIN_SECTIONS[0], ...permises] : []
}

export const titreSection = (label: string) => label.charAt(0).toUpperCase() + label.slice(1)

export const adminSection = (id: string | undefined, sections: readonly Section[], attend = false): AdminSection | undefined =>
  (sections.find((s) => s.id === id) ?? sections[attend ? 0 : 1])?.id
