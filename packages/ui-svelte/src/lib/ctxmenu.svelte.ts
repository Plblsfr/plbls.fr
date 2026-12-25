import type { IconName } from '../composants/Icon.svelte'

/** Curseur intégré au menu : `onchange` à chaque mouvement, `unite` écrite après la valeur affichée (« 120 % »). */
export type MenuCurseur = { valeur: number; min: number; max: number; pas?: number; unite?: string; onchange: (valeur: number) => void }

export type MenuRapide = { label: string; texte: string; run: () => void }

/** `sep` : trait de séparation au-dessus ; `checked` : entrée en cours (coche) ; `icone` : devant le libellé ; `aide` : une ligne grise dessous ; `inactif` : affichée, mais sans effet ; `curseur` : réglage sans action, le menu reste ouvert ; `suite` : ouvre d'autres entrées à la même place ; `rapides` : une rangée de boutons. */
export type MenuItem = { label: string; sep?: boolean; icone?: IconName; aide?: string; inactif?: boolean } & (
  | { run: () => void; danger?: boolean; checked?: boolean; curseur?: undefined; suite?: undefined; rapides?: undefined }
  | { curseur: MenuCurseur; run?: undefined; danger?: undefined; checked?: undefined; suite?: undefined; rapides?: undefined }
  | { suite: () => MenuItem[]; run?: undefined; danger?: undefined; checked?: undefined; curseur?: undefined; rapides?: undefined }
  | { rapides: MenuRapide[]; run?: undefined; danger?: undefined; checked?: undefined; curseur?: undefined; suite?: undefined }
)

/** `up` : le menu s'ouvre vers le haut, son bord bas à `y` (ancré à un élément en bas d'écran). */
export const ctxmenu = $state<{ at: { x: number; y: number; items: MenuItem[]; up?: boolean; haut?: number; opener?: Element; tactile?: boolean } | null }>({ at: null })

/** Ouvre un menu ancré sous l'élément (au-dessus avec `up`). */
export function menuFrom(el: Element, items: MenuItem[], up = false) {
  const r = el.getBoundingClientRect()
  ctxmenu.at = { x: r.left, y: up ? r.top : r.bottom, items, up, haut: r.top, opener: el }
}

// Ordonnée du menu de hauteur h : sous l'ancre (y) ; au-dessus (haut = bord haut de l'ancre) s'il manque de place en bas et qu'il en reste en haut.
export function flipY(y: number, h: number, vh: number, haut: number | undefined, marge = 8) {
  return haut !== undefined && y + h > vh - marge && haut - h >= marge ? haut - h : y
}

// Garde le menu de taille w×h entièrement dans la fenêtre : il se replie vers le haut ou la gauche près des bords.
export function placeMenu(x: number, y: number, w: number, h: number, vw: number, vh: number, marge = 8) {
  return { left: Math.max(marge, Math.min(x, vw - w - marge)), top: Math.max(marge, Math.min(y, vh - h - marge)) }
}

// Texte sélectionné à l'intérieur de `node` (vide si la sélection est ailleurs).
export function selectionIn(node: Node): string {
  const s = getSelection()
  return s && !s.isCollapsed && node.contains(s.anchorNode) && node.contains(s.focusNode) ? s.toString() : ''
}

export function selectAll(node: HTMLElement) {
  node.style.userSelect = 'text'
  node.style.setProperty('-webkit-user-select', 'text')
  const s = getSelection()
  const r = document.createRange()
  r.selectNodeContents(node)
  s?.removeAllRanges()
  s?.addRange(r)
}

// Le menu natif reste sur les champs de saisie et les liens situés dans l'élément (copier-coller, ouvrir le lien).
const NATIVE = 'input, textarea, select, a[href], [contenteditable="true"]'

const APPUI = 500
const ECART = 10
let appui: { touche: number; x: number; y: number; minuterie: ReturnType<typeof setTimeout> } | null = null

function finirAppui() {
  if (!appui) return
  clearTimeout(appui.minuterie)
  appui = null
}

function avalerClic() {
  const fin = new AbortController()
  window.addEventListener('touchend', (e) => { fin.abort(); if (e.cancelable) e.preventDefault() }, { capture: true, passive: false, signal: fin.signal })
  window.addEventListener('touchcancel', () => fin.abort(), { capture: true, signal: fin.signal })
}

// Svelte action : clic droit ou appui long du doigt sur l'élément → menu personnalisé ; `items` renvoie les entrées (vide : menu natif).
export function ctx(node: HTMLElement, items: () => MenuItem[]) {
  let entrees = items
  const montrer = (cible: Element, x: number, y: number, tactile: boolean) => {
    const t = cible.closest(NATIVE)
    const list = entrees()
    if ((t && t !== node) || !list.length) return false
    ctxmenu.at = { x, y, items: list, tactile }
    return true
  }
  const open = (e: MouseEvent) => {
    finirAppui()
    const tactile = (e as PointerEvent).pointerType === 'touch'
    const dejaOuvert = tactile && ctxmenu.at?.tactile
    if (!dejaOuvert && !montrer(e.target as Element, e.clientX, e.clientY, tactile)) return
    e.preventDefault()
    e.stopPropagation()
  }
  const poser = (e: TouchEvent) => {
    if (appui?.touche === e.timeStamp) return
    finirAppui()
    if (e.touches.length !== 1) return
    const { clientX: x, clientY: y } = e.touches[0]
    const cible = e.target as Element
    appui = { touche: e.timeStamp, x, y, minuterie: setTimeout(() => { appui = null; if (montrer(cible, x, y, true)) avalerClic() }, APPUI) }
  }
  const bouger = (e: TouchEvent) => {
    const t = e.touches[0]
    if (appui && t && Math.hypot(t.clientX - appui.x, t.clientY - appui.y) > ECART) finirAppui()
  }
  node.addEventListener('contextmenu', open)
  node.addEventListener('touchstart', poser, { passive: true })
  node.addEventListener('touchmove', bouger, { passive: true })
  node.addEventListener('touchend', finirAppui)
  node.addEventListener('touchcancel', finirAppui)
  node.dataset.ctx = ''
  return {
    update: (i: () => MenuItem[]) => (entrees = i),
    destroy: () => {
      node.removeEventListener('contextmenu', open)
      node.removeEventListener('touchstart', poser)
      node.removeEventListener('touchmove', bouger)
      node.removeEventListener('touchend', finirAppui)
      node.removeEventListener('touchcancel', finirAppui)
    },
  }
}
