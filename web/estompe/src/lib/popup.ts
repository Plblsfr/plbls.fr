import { fermableParRetour } from '@plbls/ui-svelte'

type Box = { left: number; top: number; right: number; bottom: number }

// Place une bulle de taille w×h près de `a` (au-dessus si la place le permet, sinon en dessous), toujours dans la fenêtre visible.
export function placePopup(a: Box, w: number, h: number, vw: number, vh: number, marge = 8) {
  const left = Math.max(marge, Math.min(a.left, vw - w - marge))
  const top = a.top - h >= marge ? a.top - h : Math.min(a.bottom, Math.max(marge, vh - h - marge))
  return { left, top }
}

// Svelte action : sort la bulle du flux (position fixe, donc jamais coupée par un conteneur à défilement).
export function popupAt(node: HTMLElement) {
  const anchor = node.parentElement!.getBoundingClientRect()
  const { left, top } = placePopup(anchor, node.offsetWidth, node.offsetHeight, window.innerWidth, window.innerHeight)
  node.style.position = 'fixed'
  node.style.left = `${left}px`
  node.style.top = `${top}px`
  node.style.bottom = 'auto'
}

export function fermeDehors(node: HTMLElement, p: { fermer: () => void; garder?: string }) {
  const dehors = (e: Event) => {
    const t = e.target as Element
    if (!(t instanceof Node) || node.contains(t)) return
    if (!(p.garder && t.closest?.(p.garder))) p.fermer()
  }
  const touche = (e: KeyboardEvent) => { if (e.key === 'Escape') { e.stopPropagation(); p.fermer() } }
  const retirer = fermableParRetour(() => p.fermer())
  window.addEventListener('pointerdown', dehors, true)
  window.addEventListener('scroll', dehors, { capture: true, passive: true })
  window.addEventListener('keydown', touche, true)
  return {
    update: (q: typeof p) => { p = q },
    destroy: () => {
      retirer()
      window.removeEventListener('pointerdown', dehors, true)
      window.removeEventListener('scroll', dehors, true)
      window.removeEventListener('keydown', touche, true)
    },
  }
}
