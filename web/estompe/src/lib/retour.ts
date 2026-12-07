import { fermerDerniere } from '@plbls/ui-svelte'
import { hrefs, router } from './route.svelte'

export { fermableParRetour } from '@plbls/ui-svelte'

export type Issue = 'fermer' | 'precedent' | 'accueil' | 'quitter'

export function issueRetour(o: { ouvert: boolean; peutReculer: boolean; accueil: boolean }): Issue {
  if (o.ouvert) return 'fermer'
  if (o.peutReculer) return 'precedent'
  return o.accueil ? 'quitter' : 'accueil'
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
  const issue = issueRetour({ ouvert, peutReculer, accueil: router.current.name === 'home' })
  if (issue === 'precedent') history.back()
  else if (issue === 'accueil') router.remplacer(hrefs.home())
  return issue
}
