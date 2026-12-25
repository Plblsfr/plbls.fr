export const FOCUSABLES = 'a[href], button, input, select, textarea, iframe, video[controls], [tabindex]:not([tabindex="-1"])'

export const SURCOUCHES = 'plbls-modal, [aria-modal="true"], [role="menu"]'

export function focusables(racine: ParentNode, selecteur = FOCUSABLES): HTMLElement[] {
  return [...racine.querySelectorAll<HTMLElement>(selecteur)].filter((el) => !el.hasAttribute('disabled') && !el.closest('[hidden]'))
}

export function bouclerTab(e: KeyboardEvent, racine: ParentNode | null | undefined, selecteur = FOCUSABLES): void {
  if (e.key !== 'Tab' || !racine) return
  const liste = focusables(racine, selecteur)
  e.preventDefault()
  if (!liste.length) return
  const i = liste.indexOf(document.activeElement as HTMLElement)
  const suivant = e.shiftKey ? (i <= 0 ? liste.length - 1 : i - 1) : i === liste.length - 1 ? 0 : i + 1
  liste[suivant].focus()
}

export function pieger(noeud: HTMLElement, selecteur: string = FOCUSABLES) {
  let sel = selecteur
  const touche = (e: KeyboardEvent) => bouclerTab(e, noeud, sel)
  const avant = document.activeElement
  noeud.addEventListener('keydown', touche)
  if (!noeud.hasAttribute('tabindex')) noeud.tabIndex = -1
  if (!noeud.contains(avant)) noeud.focus({ preventScroll: true })
  return {
    update: (s: string = FOCUSABLES) => (sel = s),
    destroy: () => {
      noeud.removeEventListener('keydown', touche)
      const actif = document.activeElement
      if ((!actif || actif === document.body || noeud.contains(actif)) && avant instanceof HTMLElement && avant.isConnected) avant.focus()
    },
  }
}

export function surcoucheOuverte(dans: ParentNode = document): boolean {
  return !!dans.querySelector(SURCOUCHES)
}
