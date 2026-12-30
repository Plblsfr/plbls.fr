const SEUIL = 8
const APPUI_LONG = 500
const VITESSE = 0.3
const PAUSE = 100

const EXCLUS = 'dialog, [role="dialog"], [role="alertdialog"], [popover], .marge, .marge-voile, input[type="range"], :is(input, textarea, [contenteditable]):focus'

export type Intention = 'attendre' | 'suivre' | 'ignorer'

export function intention(dx: number, dy: number, ouvert: boolean): Intention {
  if (Math.hypot(dx, dy) < SEUIL) return 'attendre'
  return (ouvert ? dx < 0 : dx > 0) && Math.abs(dx) > Math.abs(dy) * 1.5 ? 'suivre' : 'ignorer'
}

export function finitOuvert(part: number, vitesse: number): boolean {
  return Math.abs(vitesse) > VITESSE ? vitesse > 0 : part > 0.5
}

function geste(cible: Element, racine: Element, ouvert: boolean): boolean {
  if (cible.closest(EXCLUS)) return false
  for (let el: Element | null = cible; el && el !== racine; el = el.parentElement) {
    const { touchAction, overflowX } = getComputedStyle(el)
    if (touchAction !== 'auto' && touchAction !== 'manipulation') return false
    if (overflowX !== 'auto' && overflowX !== 'scroll') continue
    if (ouvert ? el.scrollLeft + el.clientWidth < el.scrollWidth - 1 : el.scrollLeft > 0) return false
  }
  return true
}

export function tiroirTactile(app: HTMLElement, etat: { ouvert: () => boolean; regler: (ouvert: boolean) => void }) {
  const etroit = matchMedia('(max-width: 900px)')
  let depart: { x: number; y: number; t: number; ouvert: boolean } | null = null
  let tiroir: HTMLElement | null = null
  let voile: HTMLElement | null = null
  let barre: HTMLElement | null = null
  let largeur = 0
  let origine = 0
  let part = 0
  let vitesse = 0
  let dernier = { x: 0, t: 0 }

  function relacher() {
    depart = null
    if (!tiroir) return
    tiroir.removeAttribute('style')
    voile?.removeAttribute('style')
    barre?.removeAttribute('style')
    tiroir = voile = barre = null
  }

  function debut(e: TouchEvent) {
    relacher()
    if (e.touches.length > 1 || !etroit.matches || document.fullscreenElement || document.documentElement.hasAttribute('data-theater') || (window.visualViewport?.scale ?? 1) > 1.01) return
    const ouvert = etat.ouvert()
    const { clientX: x, clientY: y } = e.touches[0]
    if (geste(e.target as Element, app, ouvert)) depart = { x, y, t: e.timeStamp, ouvert }
  }

  function bouge(e: TouchEvent) {
    if (!depart) return
    const { clientX: x, clientY: y } = e.touches[0]
    if (!tiroir) {
      const suite = intention(x - depart.x, y - depart.y, depart.ouvert)
      if (suite === 'attendre') return
      if (suite === 'ignorer' || !e.cancelable || e.timeStamp - depart.t > APPUI_LONG) { depart = null; return }
      tiroir = app.querySelector<HTMLElement>(':scope > .nav-drawer')
      voile = app.querySelector<HTMLElement>(':scope > .scrim')
      if (!tiroir) { depart = null; return }
      barre = app.querySelector<HTMLElement>(':scope:not([data-onglets]) > .tabbar')
      largeur = tiroir.offsetWidth
      origine = x
      dernier = { x, t: e.timeStamp }
      vitesse = 0
      Object.assign(tiroir.style, { transition: 'none', boxShadow: 'var(--o3)' })
      if (voile) Object.assign(voile.style, { transition: 'none', visibility: 'visible' })
      if (barre) Object.assign(barre.style, { transition: 'none', visibility: 'visible' })
    }
    e.preventDefault()
    part = Math.min(1, Math.max(0, (depart.ouvert ? 1 : 0) + (x - origine) / largeur))
    if (e.timeStamp > dernier.t) vitesse = (x - dernier.x) / (e.timeStamp - dernier.t)
    dernier = { x, t: e.timeStamp }
    tiroir.style.transform = `translateX(${(part - 1) * 100}%)`
    if (voile) voile.style.opacity = String(part)
    if (barre) barre.style.transform = `translateY(${(1 - part) * 101}%)`
  }

  function fin(e: TouchEvent) {
    if (depart && tiroir) {
      const ouvert = finitOuvert(part, e.timeStamp - dernier.t > PAUSE ? 0 : vitesse)
      if (ouvert && !depart.ouvert) (document.activeElement as HTMLElement | null)?.blur()
      etat.regler(ouvert)
    }
    relacher()
  }

  app.addEventListener('touchstart', debut, { passive: true })
  app.addEventListener('touchmove', bouge, { passive: false })
  app.addEventListener('touchend', fin)
  app.addEventListener('touchcancel', relacher)
  return {
    destroy() {
      app.removeEventListener('touchstart', debut)
      app.removeEventListener('touchmove', bouge)
      app.removeEventListener('touchend', fin)
      app.removeEventListener('touchcancel', relacher)
    },
  }
}
