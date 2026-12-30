import { estAnnexe } from './historique'
import { hrefs, parseHash } from './route.svelte'

/** Dernière page ouverte et dernière conversation, propres au compte : l'app mobile et la PWA s'y rouvrent (EST-28). */
const KEY = 'estompe:lastview'
type Vue = { userId?: string; href?: string; conv?: string }

function lire(userId: string): Vue {
  try {
    const vue = JSON.parse(localStorage.getItem(KEY) ?? '{}') as Vue
    return vue.userId === userId ? vue : {}
  } catch { return {} }
}

export const saveLastView = (userId: string, href: string) => {
  const r = parseHash(href)
  if (r.name === 'join' || estAnnexe(href)) return
  const conv = r.name === 'channel' || r.name === 'dm' ? href : lire(userId).conv
  try { localStorage.setItem(KEY, JSON.stringify({ userId, href: r.name === 'space' ? hrefs.space(r.space) : href, conv })) } catch { /* stockage indisponible : ignoré */ }
}

export const clearLastView = () => {
  try { localStorage.removeItem(KEY) } catch { /* ignoré */ }
}

const accessible = (href: string | undefined, servers: { id: string }[], dms: { id: string }[]) => {
  const r = parseHash(href ?? '')
  if (r.name === 'channel') return servers.some((x) => x.id === r.serverId)
  return r.name === 'dm' ? dms.some((x) => x.id === r.id) : r.name !== 'home'
}

/** Conversation de la dernière vue (« c:salon » ou « d:message privé »), ou null : destination proposée à l'envoi d'un replay. */
export function lastViewConv(userId: string, servers: { id: string }[], dms: { id: string }[]): string | null {
  const { href, conv = href } = lire(userId)
  const r = accessible(conv, servers, dms) ? parseHash(conv!) : undefined
  if (r?.name === 'dm') return `d:${r.id}`
  return r?.name === 'channel' && r.channelId ? `c:${r.channelId}` : null
}

/** Adresse à rouvrir, ou null (rien de mémorisé, autre compte, serveur ou message privé disparu). Un service retiré ramène à l'accueil (Shell). */
export function lastViewHref(userId: string, servers: { id: string }[], dms: { id: string }[]): string | null {
  const { href } = lire(userId)
  return accessible(href, servers, dms) ? href! : null
}
