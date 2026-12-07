import { hrefs, router } from './route.svelte'

export type Issue = 'fermer' | 'precedent' | 'accueil' | 'quitter'

const pile: Array<() => void> = []

export function fermableParRetour(fermer: () => void): () => void {
  const entree = () => fermer()
  pile.push(entree)
  return () => {
    const i = pile.lastIndexOf(entree)
    if (i >= 0) pile.splice(i, 1)
  }
}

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
  const dernier = pile.at(-1)
  if (!dernier) return false
  dernier()
  return true
}

export function retour(peutReculer: boolean): Issue {
  const ouvert = fermerOuvert()
  const issue = issueRetour({ ouvert, peutReculer, accueil: router.current.name === 'home' })
  if (issue === 'precedent') history.back()
  else if (issue === 'accueil') router.remplacer(hrefs.home())
  return issue
}
