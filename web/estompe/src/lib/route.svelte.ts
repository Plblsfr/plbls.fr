/** Routeur minimal sur le hash : #/ · #/s/<serveur>/<salon>[/<message>][?onglet=<onglet>] · #/s/<serveur>/parametres[/<section>] · #/dm/<id>[/<message>] · #/join/<code> · #/parametres[/<page>] · #/admin/<section>[/<id>] · #/films · #/regie/<section>[/<id>[/<détail>]] · #/stats[/<sous-section>[/<id>[/<détail>]]] · #/tirelire[/<onglet>[/<id>]] · #/griffon[/<vue>[/<id>]] · #/pellicule[/<vue>[/<id>]] · #/voyages[/v|partage|vehicules[/<id>[/feuille]]] · #/atelier · #/<espace de la plateforme>/<section> ; partout, `?<requête>` porte le filtre, l'onglet, la période et le mot cherché (`router.parametre`, `router.regler`) */
import { fermerOuvertes } from '@plbls/ui-svelte'
import { tick, untrack } from 'svelte'
import { cheminDe, Historique, normaliser } from './historique'
import { platform, platformReady } from './platform'

export type Route = { requete?: string } & (
  | { name: 'home' }
  | { name: 'channel'; serverId: string; channelId?: string; messageId?: string; reglages?: string }
  | { name: 'dm'; id: string; messageId?: string }
  | { name: 'join'; code: string }
  | { name: 'parametres'; section?: string }
  | { name: 'admin'; section?: string; id?: string }
  | { name: 'films'; section?: string; id?: string; detail?: string }
  | { name: 'regie'; section?: string; id?: string; detail?: string }
  | { name: 'stats'; section?: string; id?: string; detail?: string }
  | { name: 'tirelire'; section?: string; id?: string }
  | { name: 'griffon'; section?: string; id?: string }
  | { name: 'pellicule'; section?: string; id?: string }
  | { name: 'voyages'; section?: string; id?: string; detail?: string }
  | { name: 'atelier' }
  | { name: 'space'; space: string; section?: string }
)

export function parseHash(hash: string): Route {
  const [chemin, ...suite] = hash.replace(/^#\/?/, '').split('?')
  const requete = suite.join('?')
  return { ...lireChemin(chemin.split('/').filter(Boolean).map(decodeURIComponent)), ...(requete ? { requete } : {}) }
}

function lireChemin(parts: string[]): Route {
  if (parts[0] === 's' && parts[1] && parts[2] === 'parametres') return { name: 'channel', serverId: parts[1], reglages: parts[3] ?? '' }
  if (parts[0] === 's' && parts[1]) return { name: 'channel', serverId: parts[1], channelId: parts[2], messageId: parts[3] }
  if (parts[0] === 'dm' && parts[1]) return { name: 'dm', id: parts[1], messageId: parts[2] }
  if (parts[0] === 'join' && parts[1]) return { name: 'join', code: parts[1] }
  if (parts[0] === 'parametres') return { name: 'parametres', section: parts[1] }
  if (parts[0] === 'admin') return { name: 'admin', section: parts[1], id: parts[2] }
  if (parts[0] === 'films') return { name: 'films', section: parts[1], id: parts[2], detail: parts[3] }
  if (parts[0] === 'regie') return { name: 'regie', section: parts[1], id: parts[2], detail: parts[3] }
  if (parts[0] === 'stats') return { name: 'stats', section: parts[1], id: parts[2], detail: parts[3] }
  if (parts[0] === 'tirelire') return { name: 'tirelire', section: parts[1], id: parts[2] }
  if (parts[0] === 'griffon') return { name: 'griffon', section: parts[1], id: parts[2] }
  if (parts[0] === 'pellicule') return { name: 'pellicule', section: parts[1], id: parts[2] }
  if (parts[0] === 'voyages') return { name: 'voyages', section: parts[1], id: parts[2], detail: parts[3] }
  if (parts[0] === 'atelier') return { name: 'atelier' }
  if (parts[0] && platformReady() && platform.spaces.some((s) => s.id === parts[0])) return { name: 'space', space: parts[0], section: parts[1] }
  return { name: 'home' }
}

const suiteDe = (...parts: Array<string | number | undefined>) => parts.filter((p) => p !== undefined && p !== '').map((p) => '/' + encodeURIComponent(p!)).join('')

export const hrefs = {
  home: () => '#/',
  channel: (serverId: string, channelId?: string, onglet = '') => `#/s/${serverId}${channelId ? '/' + channelId : ''}${onglet ? '?onglet=' + onglet : ''}`,
  dm: (id: string) => `#/dm/${id}`,
  reglagesServeur: (serverId: string, section?: string) => `#/s/${serverId}/parametres${suiteDe(section)}`,
  parametres: (section?: string) => `#/parametres${suiteDe(section)}`,
  admin: (section?: string, id?: string, requete = '') => `#/admin${suiteDe(section, id)}${requete ? '?' + requete : ''}`,
  films: (section?: string, id?: string, detail?: string | number) => `#/films${suiteDe(section, id, detail)}`,
  regie: (section?: string, id?: string, detail?: string | number) => `#/regie${suiteDe(section, id, detail)}`,
  stats: (section?: string, id?: string | number, detail?: string | number) => `#/stats${section ? '/' + section : ''}${id !== undefined && id !== '' ? '/' + encodeURIComponent(id) : ''}${detail !== undefined && detail !== '' ? '/' + encodeURIComponent(detail) : ''}`,
  tirelire: (section?: string, id?: string | number, requete = '') => `#/tirelire${section ? '/' + section : ''}${id !== undefined && id !== '' ? '/' + encodeURIComponent(id) : ''}${requete ? '?' + requete : ''}`,
  griffon: (section?: string, id?: string, requete = '') => `#/griffon${section ? '/' + section : ''}${id ? '/' + encodeURIComponent(id) : ''}${requete ? '?' + requete : ''}`,
  pellicule: (section?: string, id?: string) => `#/pellicule${section ? '/' + section : ''}${id ? '/' + encodeURIComponent(id) : ''}`,
  voyages: (section?: string, id?: string, detail?: string, requete = '') => `#/voyages${section ? '/' + section : ''}${id ? '/' + encodeURIComponent(id) : ''}${id && detail ? '/' + detail : ''}${requete ? '?' + requete : ''}`,
  atelier: () => '#/atelier',
  space: (space: string, section?: string) => `#/${space}${section ? '/' + section : ''}`,
  join: (code: string) => `#/join/${encodeURIComponent(code)}`,
}

class Router {
  current = $state<Route>(parseHash(typeof location === 'undefined' ? '' : location.hash))
  adresse = $state(typeof location === 'undefined' ? '' : location.hash)
  visite = $state(0)
  private fond = $state<Route>({ name: 'home' })
  readonly historique = new Historique((hash) => this.arriver(hash))

  get page(): Route {
    return this.current.name === 'parametres' ? this.fond : this.current
  }

  go(href: string, { fermer = true } = {}) {
    const ici = untrack(() => normaliser(href) === this.adresse)
    this.arriver(normaliser(href), fermer)
    if (!ici) this.historique.pousser(href)
  }
  remplacer(href: string) {
    if (untrack(() => normaliser(href) === this.adresse)) return
    this.historique.remplacer(href)
    this.poser(normaliser(href))
  }
  relire() {
    this.poser(location.hash)
  }
  revenir(secours: string) {
    if (!this.historique.revenir()) this.remplacer(secours)
  }
  remonter(href: string, aussi?: string) {
    const vient = [href, aussi].some((h) => h && this.historique.vientDe(cheminDe(h)))
    if (!vient || !this.historique.revenir()) this.remplacer(href)
  }
  quitterAnnexe(secours: string) {
    if (!this.historique.quitterAnnexe()) this.remplacer(secours)
  }
  get fiche(): string {
    return ('id' in this.page && this.page.id) || ''
  }
  parametre(cle: string): string {
    return new URLSearchParams(this.current.requete).get(cle) ?? ''
  }
  avec(valeurs: Record<string, string | number | undefined>): string {
    const requete = new URLSearchParams(this.current.requete)
    for (const [cle, v] of Object.entries(valeurs)) {
      if (v === undefined || v === '') requete.delete(cle)
      else requete.set(cle, String(v))
    }
    return cheminDe(this.adresse) + (requete.size ? `?${requete}` : '')
  }
  regler(valeurs: Record<string, string | number | undefined>) {
    this.remplacer(untrack(() => this.avec(valeurs)))
  }
  ouvrirFiche(cle: string, id: string) {
    if (untrack(() => this.parametre(cle))) this.regler({ [cle]: id })
    else this.go(untrack(() => this.avec({ [cle]: id })))
  }
  fermerFiche(cle: string) {
    if (untrack(() => this.parametre(cle))) this.remonter(untrack(() => this.avec({ [cle]: '' })))
  }
  suivreLiens() {
    document.addEventListener('click', (e) => {
      if (e.defaultPrevented || e.button !== 0 || e.ctrlKey || e.metaKey || e.shiftKey || e.altKey) return
      const lien = (e.target as Element | null)?.closest?.<HTMLAnchorElement>('a[href^="#/"]')
      if (!lien || lien.target || lien.hasAttribute('download')) return
      e.preventDefault()
      const href = lien.getAttribute('href')!
      if (lien.dataset.retour !== undefined) this.remonter(href, lien.dataset.retour)
      else this.go(href)
    })
  }

  private arriver(hash: string, refermer = true) {
    const fermer = refermer && untrack(() => cheminDe(hash) !== cheminDe(this.adresse)) ? fermerOuvertes() : undefined
    untrack(() => this.visite++)
    this.poser(hash)
    if (fermer) void tick().then(fermer)
  }

  private poser(hash: string) {
    untrack(() => { if (this.current.name !== 'parametres') this.fond = this.current })
    this.adresse = hash
    this.current = parseHash(hash)
  }
}

export const router = new Router()
