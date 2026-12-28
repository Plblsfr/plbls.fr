import type { Capacites, Me } from './types'

export type Right = 'access' | 'admin'

export const rightsOf = (me: Me): Right[] =>
  me.rights ?? [...(me.allowed ? (['access'] as const) : []), ...(me.admin ? (['admin'] as const) : [])]

export const autorise = (caps: Capacites | null | undefined, nom: string, ressource = '*'): boolean => {
  if (!caps) return true
  const c = caps[nom]
  if (!c || c.deny.includes('*') || c.deny.includes(ressource)) return false
  return c.allow.includes('*') || c.allow.includes(ressource)
}
