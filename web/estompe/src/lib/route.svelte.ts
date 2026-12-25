/** Routeur minimal sur le hash : #/ · #/s/<serveur>/<salon>[/<message>][?onglet=<onglet>] · #/dm/<id>[/<message>] · #/join/<code> · #/admin/<section>[/<id>] · #/films · #/regie/<section> · #/stats[/<sous-section>[/<id>[/<détail>]]] · #/tirelire[/<onglet>[/<id>]][?<filtres>] · #/griffon[/<vue>[/<id>]][?<requête>] · #/pellicule[/<vue>[/<id>]] · #/voyages[/v|partage|vehicules[/<id>[/feuille]]][?m=<message>] · #/<espace de la plateforme>/<section>  */
import { platform, platformReady } from './platform'


export type Route =
  | { name: 'home' }
  | { name: 'channel'; serverId: string; channelId?: string; messageId?: string; onglet?: string }
  | { name: 'dm'; id: string; messageId?: string }
  | { name: 'join'; code: string }
  | { name: 'admin'; section?: string; id?: string }
  | { name: 'films'; section?: string; id?: string }
  | { name: 'regie'; section?: string }
  | { name: 'stats'; section?: string; id?: string; detail?: string }
  | { name: 'tirelire'; section?: string; id?: string; requete?: string }
  | { name: 'griffon'; section?: string; id?: string; requete?: string }
  | { name: 'pellicule'; section?: string; id?: string }
  | { name: 'voyages'; section?: string; id?: string; detail?: string; requete?: string }
  | { name: 'space'; space: string; section?: string }

export function parseHash(hash: string): Route {
  const [chemin, ...suite] = hash.replace(/^#\/?/, '').split('?')
  const requete = suite.join('?')
  const parts = chemin.split('/').filter(Boolean).map(decodeURIComponent)
  const onglet = new URLSearchParams(requete).get('onglet')
  if (parts[0] === 's' && parts[1]) return { name: 'channel', serverId: parts[1], channelId: parts[2], messageId: parts[3], ...(onglet ? { onglet } : {}) }
  if (parts[0] === 'dm' && parts[1]) return { name: 'dm', id: parts[1], messageId: parts[2] }
  if (parts[0] === 'join' && parts[1]) return { name: 'join', code: parts[1] }
  if (parts[0] === 'admin') return { name: 'admin', section: parts[1], ...(parts[2] ? { id: parts[2] } : {}) }
  if (parts[0] === 'films') return { name: 'films', section: parts[1], id: parts[2] }
  if (parts[0] === 'regie') return { name: 'regie', section: parts[1] }
  if (parts[0] === 'stats') return { name: 'stats', section: parts[1], id: parts[2], detail: parts[3] }
  if (parts[0] === 'tirelire') return { name: 'tirelire', section: parts[1], id: parts[2], ...(requete ? { requete } : {}) }
  if (parts[0] === 'griffon') return { name: 'griffon', section: parts[1], id: parts[2], ...(requete ? { requete } : {}) }
  if (parts[0] === 'pellicule') return { name: 'pellicule', section: parts[1], id: parts[2] }
  if (parts[0] === 'voyages') return { name: 'voyages', section: parts[1], id: parts[2], detail: parts[3], ...(requete ? { requete } : {}) }
  if (parts[0] && platformReady() && platform.spaces.some((s) => s.id === parts[0])) return { name: 'space', space: parts[0], section: parts[1] }
  return { name: 'home' }
}

export const hrefs = {
  home: () => '#/',
  channel: (serverId: string, channelId?: string, onglet = '') => `#/s/${serverId}${channelId ? '/' + channelId : ''}${onglet ? '?onglet=' + onglet : ''}`,
  dm: (id: string) => `#/dm/${id}`,
  admin: (section?: string, id?: string | number) => `#/admin${section ? '/' + section : ''}${section && id !== undefined && id !== '' ? '/' + encodeURIComponent(id) : ''}`,
  films: (section?: string, id?: string) => `#/films${section ? '/' + section : ''}${id ? '/' + encodeURIComponent(id) : ''}`,
  regie: (section?: string) => `#/regie${section ? '/' + section : ''}`,
  stats: (section?: string, id?: string | number, detail?: string | number) => `#/stats${section ? '/' + section : ''}${id !== undefined && id !== '' ? '/' + encodeURIComponent(id) : ''}${detail !== undefined && detail !== '' ? '/' + encodeURIComponent(detail) : ''}`,
  tirelire: (section?: string, id?: string | number, requete = '') => `#/tirelire${section ? '/' + section : ''}${id !== undefined && id !== '' ? '/' + encodeURIComponent(id) : ''}${requete ? '?' + requete : ''}`,
  griffon: (section?: string, id?: string, requete = '') => `#/griffon${section ? '/' + section : ''}${id ? '/' + encodeURIComponent(id) : ''}${requete ? '?' + requete : ''}`,
  pellicule: (section?: string, id?: string) => `#/pellicule${section ? '/' + section : ''}${id ? '/' + encodeURIComponent(id) : ''}`,
  voyages: (section?: string, id?: string, detail?: string, requete = '') => `#/voyages${section ? '/' + section : ''}${id ? '/' + encodeURIComponent(id) : ''}${id && detail ? '/' + detail : ''}${requete ? '?' + requete : ''}`,
  space: (space: string, section?: string) => `#/${space}${section ? '/' + section : ''}`,
  join: (code: string) => `#/join/${encodeURIComponent(code)}`,
}

class Router {
  current = $state<Route>(parseHash(typeof location === 'undefined' ? '' : location.hash))
  constructor() {
    if (typeof window !== 'undefined') window.addEventListener('hashchange', () => (this.current = parseHash(location.hash)))
  }
  go(href: string) {
    if (location.hash === href) this.current = parseHash(href)
    else location.hash = href
  }
  remplacer(href: string) {
    if (location.hash !== href) history.replaceState(history.state, '', href)
    this.current = parseHash(href)
  }
}

export const router = new Router()

export const idAdmin = (section: string): string | undefined => {
  const r = router.current
  return r.name === 'admin' && r.section === section ? r.id : undefined
}
