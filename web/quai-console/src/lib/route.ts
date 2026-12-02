export interface RouteConsole { section?: string; id?: string }

export const SECTIONS = ['service', 'service-nouveau', 'service-modifier', 'coffre', 'registre', 'dns', 'backups', 'sondes', 'alertes', 'journal', 'mise-a-jour', 'import'] as const

const AVEC_ID = new Set<string>(['service', 'service-modifier', 'coffre', 'dns', 'backups', 'sondes'])

export function lireHash(hash: string): RouteConsole {
  const parts = hash.replace(/^#\/?/, '').split('?')[0].split('/').filter(Boolean).map((p) => { try { return decodeURIComponent(p) } catch { return p } })
  const [section, id] = parts
  if (!section || !(SECTIONS as readonly string[]).includes(section)) return {}
  if ((section === 'service' || section === 'service-modifier') && !id) return {}
  return AVEC_ID.has(section) && id ? { section, id } : { section }
}

export function lien(section?: string, id?: string): string {
  return `#/${section ? section : ''}${section && id ? `/${encodeURIComponent(id)}` : ''}`
}
