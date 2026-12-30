import { fermableParRetour, fermerDerniere } from '@plbls/ui-svelte'
import { platform } from './platform'
import { estAnnexe } from './historique'
import { hrefs, router } from './route.svelte'

export { fermableParRetour } from '@plbls/ui-svelte'

export type Issue = 'fermer' | 'menu' | 'precedent' | 'accueil' | 'quitter'
export type EtatTiroir = 'absent' | 'ferme' | 'ouvert'
export interface Tiroir { ouvert: () => boolean; ouvrir: () => void }

export function issueRetour(o: { ouvert: boolean; peutReculer: boolean; accueil: boolean; tiroir?: EtatTiroir }): Issue {
  if (o.ouvert) return 'fermer'
  if (o.tiroir === 'ferme') return 'menu'
  if (o.tiroir === 'ouvert') return 'quitter'
  if (o.peutReculer) return 'precedent'
  return o.accueil ? 'quitter' : 'accueil'
}

const tiroirs: Tiroir[] = []

export function tiroirParRetour(tiroir: Tiroir): () => void {
  tiroirs.push(tiroir)
  return () => {
    const i = tiroirs.lastIndexOf(tiroir)
    if (i >= 0) tiroirs.splice(i, 1)
  }
}

export const tiroirOuvert = (fermer: () => void) => (platform.retourNatif ? undefined : fermableParRetour(fermer))

export function suivrePleinEcran() {
  let retirer: (() => void) | undefined
  document.addEventListener('fullscreenchange', () => {
    retirer?.()
    retirer = document.fullscreenElement
      ? fermableParRetour(() => {
          retirer?.()
          void document.exitFullscreen().catch(() => {})
        })
      : undefined
  })
}

export function suivrePopovers() {
  const retraits = new WeakMap<HTMLElement, () => void>()
  document.addEventListener('toggle', (e) => {
    const el = e.target
    if (!(el instanceof HTMLElement) || el.popover !== 'auto') return
    retraits.get(el)?.()
    if ((e as ToggleEvent).newState !== 'open') return
    const retirer = fermableParRetour(() => {
      retirer()
      if (el.matches(':popover-open')) el.hidePopover()
    })
    retraits.set(el, retirer)
  }, true)
}

function tiroirVisible(): Tiroir | undefined {
  const tiroir = tiroirs.at(-1)
  if (!tiroir || estAnnexe(router.adresse) || document.documentElement.hasAttribute('data-theater')) return undefined
  return typeof matchMedia === 'function' && matchMedia('(max-width: 900px)').matches ? tiroir : undefined
}

function fermerOuvert(): boolean {
  if (document.fullscreenElement) {
    void document.exitFullscreen().catch(() => {})
    return true
  }
  const popover = document.querySelector<HTMLElement>(':popover-open')
  if (popover) {
    popover.hidePopover()
    return true
  }
  return fermerDerniere()
}

export function retour(peutReculer: boolean): Issue {
  const ouvert = fermerOuvert()
  const tiroir = ouvert ? undefined : tiroirVisible()
  const etat: EtatTiroir = !tiroir ? 'absent' : tiroir.ouvert() ? 'ouvert' : 'ferme'
  const issue = issueRetour({ ouvert, peutReculer, accueil: router.current.name === 'home', tiroir: etat })
  if (issue === 'menu') tiroir?.ouvrir()
  else if (issue === 'precedent') history.back()
  else if (issue === 'accueil') router.remplacer(hrefs.home())
  return issue
}
