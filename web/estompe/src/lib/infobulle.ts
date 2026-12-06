import { computePosition, flip, offset, shift } from '@floating-ui/dom'

const DELAI = 450
const ENCHAINEMENT = 500
const ATTRIBUT = 'data-infobulle'

let bulle: HTMLElement | null = null
let hote: Element | null = null
let texte = ''
let retire = false
let decrit = false
let minuteur = 0
let fermeeLe = -Infinity
let observateur: MutationObserver | null = null
let installe = false

function creerBulle() {
  if (bulle?.isConnected) return bulle
  bulle = document.createElement('div')
  bulle.id = 'infobulle'
  bulle.className = 'plbls-tooltip infobulle'
  bulle.setAttribute('role', 'tooltip')
  bulle.setAttribute('popover', 'manual')
  document.body.append(bulle)
  return bulle
}

function visible() {
  return !!bulle?.classList.contains('est-ouverte')
}

function surveiller(cible: Element) {
  observateur = new MutationObserver(() => {
    const nouveau = cible.getAttribute('title')
    if (nouveau === null) return
    cible.removeAttribute('title')
    if (!nouveau.trim()) return fermer()
    texte = nouveau.trim()
    cible.setAttribute(ATTRIBUT, texte)
    if (visible() && bulle) { bulle.textContent = texte; void placer() }
  })
  observateur.observe(cible, { attributes: true, attributeFilter: ['title'] })
}

function ouvrir(cible: Element, souris: boolean) {
  if (cible === hote) return
  fermer()
  const t = cible.getAttribute('title')?.trim()
  if (!t) return
  hote = cible
  texte = t
  if (souris) {
    cible.removeAttribute('title')
    cible.setAttribute(ATTRIBUT, t)
    retire = true
    surveiller(cible)
  }
  minuteur = window.setTimeout(afficher, performance.now() - fermeeLe < ENCHAINEMENT ? 0 : DELAI)
}

function afficher() {
  if (!hote?.isConnected) return fermer()
  const b = creerBulle()
  b.textContent = texte
  b.classList.remove('est-placee')
  b.classList.add('est-ouverte')
  b.showPopover()
  if (!hote.hasAttribute('aria-describedby')) { hote.setAttribute('aria-describedby', b.id); decrit = true }
  void placer()
}

async function placer() {
  const cible = hote
  const b = bulle
  if (!cible || !b) return
  const { x, y, placement } = await computePosition(cible, b, { strategy: 'fixed', placement: 'top', middleware: [offset(8), flip({ crossAxis: false, fallbackPlacements: ['bottom', 'right', 'left'] }), shift({ padding: 8 })] })
  if (cible !== hote || !visible()) return
  b.style.left = `${x}px`
  b.style.top = `${y}px`
  b.dataset.placement = placement
  b.classList.add('est-placee')
}

function masquer() {
  window.clearTimeout(minuteur)
  if (hote && decrit) hote.removeAttribute('aria-describedby')
  decrit = false
  if (visible() && bulle) {
    fermeeLe = performance.now()
    bulle.classList.remove('est-ouverte', 'est-placee')
    if (bulle.matches(':popover-open')) bulle.hidePopover()
  }
}

export function fermer() {
  masquer()
  observateur?.disconnect()
  observateur = null
  if (hote) {
    if (retire && !hote.hasAttribute('title')) hote.setAttribute('title', texte)
    hote.removeAttribute(ATTRIBUT)
  }
  hote = null
  texte = ''
  retire = false
}

const accepte = (el: Element | null) => (el && !el.localName.includes('-') && el.localName !== 'iframe' ? el : null)

const hoteSous = (cible: EventTarget | null) => (cible instanceof Element ? accepte(cible.closest(`[title], [${ATTRIBUT}]`)) : null)

export function installerInfobulles() {
  if (installe || typeof document === 'undefined' || !('showPopover' in HTMLElement.prototype)) return
  installe = true
  document.addEventListener('pointerover', (e) => {
    if (e.pointerType === 'touch') return
    const cible = hoteSous(e.target)
    if (cible === hote) return
    if (cible) ouvrir(cible, true)
    else fermer()
  })
  document.addEventListener('pointerout', (e) => {
    if (hote && !(e.relatedTarget instanceof Node && hote.contains(e.relatedTarget))) fermer()
  })
  document.addEventListener('focusin', (e) => {
    const cible = e.target
    if (cible instanceof Element && accepte(cible) && cible.hasAttribute('title') && cible.matches(':focus-visible')) ouvrir(cible, false)
  })
  document.addEventListener('focusout', (e) => {
    if (e.target === hote && !retire) fermer()
  })
  document.addEventListener('pointerdown', masquer, true)
  document.addEventListener('wheel', masquer, { capture: true, passive: true })
  document.addEventListener('scroll', masquer, { capture: true, passive: true })
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape') masquer() })
  window.addEventListener('blur', () => fermer())
}
