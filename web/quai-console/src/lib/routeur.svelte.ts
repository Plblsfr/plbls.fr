import { lien, lireHash, type RouteConsole } from './route'

class Routeur {
  courante = $state<RouteConsole>(lireHash(globalThis.location?.hash ?? ''))

  constructor() {
    globalThis.addEventListener?.('hashchange', () => (this.courante = lireHash(location.hash)))
  }

  aller(href: string) {
    if (!href.startsWith('#')) return void location.assign(href)
    if (location.hash === href) this.courante = lireHash(href)
    else location.hash = href
  }

  lien = lien
}

export const routeur = new Routeur()
