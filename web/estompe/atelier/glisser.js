const DESSIN = ['display', 'position', 'inset', 'box-sizing', 'width', 'height', 'margin', 'padding', 'border', 'border-radius', 'background', 'color', 'font', 'letter-spacing', 'line-height', 'text-align', 'text-transform', 'text-decoration', 'white-space', 'text-overflow', 'overflow', 'box-shadow', 'opacity', 'flex', 'flex-direction', 'flex-wrap', 'align-items', 'align-self', 'justify-content', 'gap', 'grid-template-columns', 'grid-template-rows', 'grid-area', 'object-fit', 'transform', 'translate', 'fill', 'stroke', 'stroke-width', 'stroke-linecap', 'stroke-linejoin', 'visibility', '-webkit-line-clamp', '-webkit-box-orient', 'mask', 'clip-path', 'list-style']
const FERMES = 'button, a, label, p, h1, h2, h3, h4, h5, h6, svg, select, span, ul:empty'
const visible = (r) => r.width > 2 && r.height > 2

const freres = (el) => [...el.parentElement.children].filter((x) => x !== el && x.id !== 'at-repere' && visible(x.getBoundingClientRect()) && getComputedStyle(x).position !== 'absolute')

export function fantome(el) {
  const c = el.cloneNode(true), r = el.getBoundingClientRect(), copies = [c, ...c.querySelectorAll('*')]
  ;[el, ...el.querySelectorAll('*')].slice(0, 240).forEach((e, i) => { const s = getComputedStyle(e); copies[i].style.cssText = DESSIN.map((p) => `${p}:${s.getPropertyValue(p)}`).join(';') })
  for (const x of copies) { x.removeAttribute('id'); x.removeAttribute('data-choisi') }
  Object.assign(c.style, { position: 'static', margin: '0', translate: 'none', width: `${r.width}px`, height: `${r.height}px`, boxSizing: 'border-box' })
  return c
}

export function enveloppe(el) {
  for (let p = el.parentElement; p && p !== el.ownerDocument.body; el = p, p = p.parentElement) {
    const a = el.getBoundingClientRect(), b = p.getBoundingClientRect()
    const seul = !freres(el).length && !(p.childNodes.length > 1 && [...p.childNodes].some((n) => n.nodeType === 3 && n.data.trim())), marge = seul ? 48 : 12
    if (p.matches('main, dialog, [data-zone], .at-boite') || b.width - a.width > marge || b.height - a.height > marge) break
  }
  return el
}


export function enLigne(parent, r) {
  const s = getComputedStyle(parent)
  if (s.display.includes('flex')) return s.flexDirection.startsWith('row')
  return [...parent.children].some((x) => { const q = x.getBoundingClientRect(); return visible(q) && (q.left >= r.right - 1 || q.right <= r.left + 1) && q.top < r.bottom - 4 && q.bottom > r.top + 4 })
}

function bord(x, y, e) {
  const r = e.getBoundingClientRect(), ligne = enLigne(e.parentElement, r)
  const [p, a, b, q, c, d] = ligne ? [x, r.left, r.right, y, r.top, r.bottom] : [y, r.top, r.bottom, x, r.left, r.right]
  const apres = p > (a + b) / 2, hors = Math.max(0, c - q, q - d)
  return { e, r, ligne, apres, loin: Math.hypot(Math.abs(p - (apres ? b : a)), hors) }
}

const jumeau = (a, b) => a.localName === b.localName && a.classList[0] === b.classList[0] && !a.dataset.neuf

export function fente(doc, x, y, el, portee) {
  const dessous = doc.elementFromPoint(x, y)
  if (!dessous || dessous === doc.documentElement || el.contains(dessous)) return null
  const chaine = []
  for (let e = dessous; e && e !== doc.body; e = e.parentElement) chaine.push(e)
  const vide = chaine.find((e) => e.matches('[data-zone], .at-boite'))
  if (vide && !freres({ parentElement: vide }).some((x) => x !== el)) return { parent: vide, suivant: null, r: vide.getBoundingClientRect(), dedans: true }
  const pareil = el.isConnected && chaine.find((e) => e.parentElement === el.parentElement)
  let choix = null
  if (pareil && jumeau(el, pareil)) choix = bord(x, y, pareil)
  const liste = !!choix
  if (!choix) {
    const pistes = [...new Set([...chaine.slice(0, -1), ...[...dessous.children].slice(0, 80)].map(enveloppe))].filter((e) => e !== el && !el.contains(e) && e.id !== 'at-repere' && !e.parentElement.closest(FERMES) && visible(e.getBoundingClientRect()) && !/absolute|fixed/.test(getComputedStyle(e).position))
    for (const e of pistes) { const b = bord(x, y, e); if (b.loin <= portee && (!choix || b.loin < choix.loin - 6 || (b.loin < choix.loin + 6 && b.e.contains(choix.e)))) choix = b }
  }
  if (!choix) return null
  let suivant = choix.apres ? choix.e.nextElementSibling : choix.e
  if (suivant === el) suivant = el.nextElementSibling
  if (el.isConnected && choix.e.parentElement === el.parentElement && suivant === el.nextElementSibling && !el.dataset.pose) return liste ? { reste: true } : null
  return { parent: choix.e.parentElement, suivant, r: choix.r, ligne: choix.ligne, apres: choix.apres }
}

export const traitDeFente = ({ r, ligne, apres, dedans }) => dedans ? [r.left, r.top, r.width, r.height] : ligne ? [(apres ? r.right : r.left) - 2, r.top, 4, r.height] : [r.left, (apres ? r.bottom : r.top) - 2, r.width, 4]

const coupe = (e) => /auto|scroll|hidden|clip/.test(getComputedStyle(e).overflow) || e.matches('dialog')
export const conteneur = (e) => { while (e?.parentElement && e.localName !== 'body' && !coupe(e)) e = e.parentElement; return e }

export function defiler(doc, x, y) {
  for (let e = doc.elementFromPoint(x, y); e; e = e.parentElement) {
    if (e.scrollHeight <= e.clientHeight + 4 || !/auto|scroll/.test(getComputedStyle(e).overflowY)) continue
    const r = e.getBoundingClientRect(), v = y < r.top + 50 ? -14 : y > r.bottom - 50 ? 14 : 0, avant = e.scrollTop
    e.scrollTop += v
    if (e.scrollTop !== avant) return true
  }
  return false
}
