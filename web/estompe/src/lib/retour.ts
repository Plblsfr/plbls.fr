import { fermerDerniere } from '@plbls/ui-svelte'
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

function tiroirVisible(): Tiroir | undefined {
  const tiroir = tiroirs.at(-1)
  if (!tiroir || document.documentElement.hasAttribute('data-theater')) return undefined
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
