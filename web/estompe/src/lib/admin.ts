import type { Capacites, Me } from './types'

export type Right = 'access' | 'admin'

export const ADMIN_SECTIONS = [
  { id: 'stats', label: 'Statistiques', groupe: 'Plbls' },
  { id: 'servers', label: 'Serveurs', groupe: 'Plbls' },
  { id: 'badges', label: 'Badges', groupe: 'Plbls' },
  { id: 'nouveautes', label: 'Nouveautés', groupe: 'Annonces' },
  { id: 'evenements', label: 'Évènements', groupe: 'Annonces' },
  { id: 'bot', label: 'Écrire aux gens', groupe: 'Annonces' },
  { id: 'limites', label: 'Limites', groupe: 'Technique' },
  { id: 'logs', label: 'Journal', groupe: 'Technique' },
] as const

export const adminSection = (id: string | undefined) => ADMIN_SECTIONS.find((s) => s.id === id) ?? ADMIN_SECTIONS[0]

export const rightsOf = (me: Me): Right[] =>
  me.rights ?? [...(me.allowed ? (['access'] as const) : []), ...(me.admin ? (['admin'] as const) : [])]

export const autorise = (caps: Capacites | null | undefined, nom: string, ressource = '*'): boolean => {
  if (!caps) return true
  const c = caps[nom]
  if (!c || c.deny.includes('*') || c.deny.includes(ressource)) return false
  return c.allow.includes('*') || c.allow.includes(ressource)
}
