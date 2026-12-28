import { BLOCS, STYLES, COULEURS, CSS_BLOCS } from './catalogue.js'
import { SOURCES } from './sources.js'
import { PAGES } from './pages.js'
import { imageDe, stylesDe } from './image.js'
import { conteneur, defiler, enLigne, enveloppe, fantome, fente, traitDeFente } from './glisser.js'
const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)]
const vrai = $('#vrai'), calque = $('#calque'), cadre = $('#cadre'), scene = $('#scene'), panneau = $('#panneau'), tiroir = $('#tiroir'), barre = $('#barre'), etiquette = $('#etiquette')
const ech = (t) => String(t ?? '').replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c])
const icone = (d) => `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="${d}"/></svg>`
const plat = (t) => t.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase()
const petit = matchMedia('(max-width: 860px)')
const memoire = { lire: (k) => { try { return JSON.parse(localStorage.getItem('atelier.' + k)) } catch { return null } }, garder: (k, v) => { try { localStorage.setItem('atelier.' + k, JSON.stringify(v)) } catch {} } }
const etat = { mode: 'voir', taille: petit.matches ? 'tel' : 'ordi', profil: 'commun', app: 'plbls', outil: 'choisir', dessin: 'crayon', encre: '#c02a2a', sel: null, passe: [], traits: [], ouvert: null, texte: { titre: '', pourquoi: '' }, idees: memoire.lire('idees') ?? [] }
let D = null, traits = null, repere = null, prise = null, plume = null

let minuterieDit
const dire = (t) => { $('#dit').textContent = t; clearTimeout(minuterieDit); minuterieDit = setTimeout(() => { $('#dit').textContent = '' }, 2000) }
const adresse = () => { try { return vrai.contentWindow.location.hash || '#/' } catch { return '#/' } }
const nomPage = () => { const h = adresse(); const p = PAGES.flatMap((g) => g.pages).find((x) => x.h === h && x.scene === etat.scene && (x.profil ?? 'commun') === etat.profil && (x.app ?? 'plbls') === etat.app); return p?.n ?? ((vrai.contentDocument?.title ?? '').replace(/^\(\d+\) /, '').replace(/ · Plbls$/, '') || 'Plbls') }

function cadrer() {
  const L = scene.clientWidth, H = scene.clientHeight, tel = etat.taille === 'tel', etroit = L < 700
  const w = tel ? (etroit ? L : 412) : Math.max(1280, L), h0 = tel ? (etroit ? H : Math.min(H, 880)) : 0
  const h = tel ? h0 : H / Math.min(1, L / w)
  if (etat.mode === 'voir' || !cadre.style.width) { cadre.style.width = w + 'px'; cadre.style.height = h + 'px' }
  if (etat.mode === 'modifier' && !tel) cadre.style.height = H / Math.min(1, L / parseFloat(cadre.style.width)) + 'px'
  const cw = parseFloat(cadre.style.width), ch = parseFloat(cadre.style.height), k = Math.min(1, L / cw, petit.matches ? 1 : H / ch)
  cadre.style.transform = `scale(${k})`; cadre.style.left = (L - cw * k) / 2 + 'px'; cadre.dataset.k = k
  suivre()
}
function suivre() {
  if (prise) return
  let y = 0
  if (petit.matches && etat.mode === 'modifier' && etat.sel?.isConnected) {
    const k = +cadre.dataset.k, r = etat.sel.getBoundingClientRect(), libre = panneau.getBoundingClientRect().top - scene.getBoundingClientRect().top
    y = Math.min(0, Math.max(libre - r.bottom * k - 16, -r.top * k + 60, libre - parseFloat(cadre.style.height) * k))
  }
  cadre.style.translate = `0 ${y}px`; cadre.dataset.y = y
  outiller()
}
new ResizeObserver(cadrer).observe(scene)

function entete() {
  const m = etat.mode === 'modifier'
  $('#etape').textContent = m ? 'Étape 2 sur 3 : modifie' : 'Étape 1 sur 3 : choisis la page'
  $('#titre').textContent = m ? etat.page : nomPage()
  $('#modifier').textContent = m ? 'Terminé' : 'Modifier'
  $('#quitter').hidden = m || parent === window; $('#pages').hidden = m; $('#taille').hidden = m; $('#annuler').hidden = !m
  $('#annuler').disabled = !etat.passe.length
  $$('#taille button').forEach((b) => b.setAttribute('aria-pressed', b.dataset.t === etat.taille))
}

function charger(profil = 'commun', hash = '#/', app = 'plbls') {
  etat.profil = profil; etat.app = app
  if (app === 'windows' && etat.taille === 'tel') { etat.taille = 'ordi'; cadrer() }
  $('#attente').hidden = false
  vrai.src = `${app === 'windows' ? 'windows/index' : 'web'}.html?${profil}${hash}`
}
vrai.addEventListener('load', () => {
  const w = vrai.contentWindow
  let n = 0
  const pret = setInterval(() => { if (++n > 60 || (w.document.querySelector('#app')?.innerText ?? '').length > 40) { clearInterval(pret); $('#attente').hidden = true; entete() } }, 150)
  new w.MutationObserver(() => etat.mode === 'voir' && ($('#titre').textContent = nomPage())).observe(w.document.head, { subtree: true, childList: true, characterData: true })
  w.addEventListener('hashchange', () => { if (etat.scene && !PAGES.some((g) => g.pages.some((p) => p.scene === etat.scene && p.h === adresse()))) etat.scene = undefined; entete() })
  if (etat.suite) { const s = etat.suite; etat.suite = null; mettreEnScene(s) }
  w.addEventListener('popstate', entete)
})
async function mettreEnScene(nom) {
  $('#attente').hidden = false
  try { await vrai.contentWindow.VIVANT.scene(nom) } catch (e) { console.warn(e) }
  etat.scene = nom; $('#attente').hidden = true; entete()
}
const aller = (p) => {
  tiroir.close()
  etat.scene = undefined; etat.suite = p.scene
  if ((p.profil ?? 'commun') !== etat.profil || (p.app ?? 'plbls') !== etat.app) return charger(p.profil, p.h, p.app)
  const w = vrai.contentWindow, a = w.document.createElement('a')
  if (!p.scene) w.VIVANT?.quitter()
  a.href = p.h; w.document.body.append(a); a.click(); a.remove()
  if (p.scene) { etat.suite = null; void mettreEnScene(p.scene) }
  setTimeout(entete, 60)
}

/* ---------- La photo de la page, qui devient modifiable ---------- */
const HORS = 'script, link[rel=modulepreload], link[rel=manifest], noscript'
const garder = (im, el) => { const s = getComputedStyle(el); for (const x of ['width', 'height', 'position', 'inset', 'display', 'transform', 'borderRadius', 'background', 'opacity', 'objectFit']) im.style[x] = s[x] }
const sons = new Map()
function taire(oui) {
  if (!oui) { sons.forEach((m, v) => { v.muted = m }); return sons.clear() }
  const w = vrai.contentWindow
  for (const d of [w.document, ...[...w.document.querySelectorAll('iframe')].map((f) => { try { return f.contentDocument } catch { return null } })]) d?.querySelectorAll('video, audio').forEach((v) => { sons.set(v, v.muted); v.muted = true })
}
function photographier(doc) {
  const copie = doc.documentElement.cloneNode(true)
  const a = [...doc.documentElement.querySelectorAll('*')], b = [...copie.querySelectorAll('*')]
  a.forEach((el, i) => {
    const c = b[i], t = el.localName
    if (t === 'canvas') { const im = doc.createElement('img'); for (const x of el.attributes) im.setAttribute(x.name, x.value); garder(im, el); try { im.src = el.toDataURL() } catch {} c.replaceWith(im) }
    else if (t === 'video' || t === 'iframe') {
      let v = el; if (t === 'iframe') try { v = el.contentDocument.querySelector('video') } catch { v = null }
      const im = doc.createElement('img'), k = doc.createElement('canvas'); for (const x of el.attributes) if (!/^(src|srcdoc|poster|autoplay|controls|allow)$/.test(x.name)) im.setAttribute(x.name, x.value)
      garder(im, el); if (t === 'iframe') im.style.objectFit = 'contain'; im.alt = 'Vidéo'
      k.width = v?.videoWidth || 16; k.height = v?.videoHeight || 9; try { const x = k.getContext('2d'); if (v?.videoWidth) x.drawImage(v, 0, 0); else x.fillRect(0, 0, 16, 9); im.src = k.toDataURL('image/jpeg', 0.85) } catch {}
      c.replaceWith(im)
    }
    else if (t === 'input') { c.setAttribute('value', el.value); c.toggleAttribute('checked', el.checked) }
    else if (t === 'textarea') c.textContent = el.value
    else if (t === 'option') c.toggleAttribute('selected', el.selected)
    if (el.scrollTop || el.scrollLeft) c.dataset.defile = el.scrollTop + ',' + el.scrollLeft
    try { if (el.matches(':modal')) { c.dataset.modale = ''; c.removeAttribute('open') } else if (el.matches(':popover-open')) c.dataset.bulle = '' } catch {}
  })
  const styles = [...doc.styleSheets].filter((s) => !s.href && !s.ownerNode?.textContent).concat(doc.adoptedStyleSheets ?? []).map((s) => { try { return [...s.cssRules].map((r) => r.cssText).join('\n') } catch { return '' } }).join('\n')
  copie.querySelectorAll(HORS).forEach((e) => e.remove())
  copie.querySelectorAll('link[href]').forEach((l) => l.setAttribute('href', new URL(l.getAttribute('href'), doc.baseURI).href))
  let n = 0
  copie.querySelector('body').querySelectorAll('*').forEach((e) => { e.dataset.at = ++n })
  const tete = copie.querySelector('head')
  tete.insertAdjacentHTML('afterbegin', `<base href="${ech(doc.baseURI.split('#')[0])}">`)
  const st = doc.createElement('style'); st.textContent = styles + `\n*,*::before,*::after{animation-duration:0s!important;animation-delay:0s!important;transition:none!important;caret-color:transparent}
html{-webkit-user-select:none;user-select:none;touch-action:pan-x pan-y}[data-neuf]{min-width:0}.at-boite{display:flex;flex-direction:column;gap:12px;min-height:44px}.at-boite:empty,[data-zone]:empty{min-height:64px;outline:2px dashed var(--gris-2);outline-offset:-3px}
[data-neuf] :is(h1,h2,h3,p,ul,ol),:is(h1,h2,h3,p,ul,ol)[data-neuf]{margin-block:0}\n` + CSS_BLOCS + `
#at-repere{all:unset;position:fixed;inset:0;width:100vw;height:100vh;margin:0;padding:0;border:0;background:none;overflow:visible;pointer-events:none;z-index:2147483647}#at-repere.dessine{pointer-events:auto;touch-action:none;cursor:crosshair}
#at-repere>i{position:absolute;box-sizing:border-box;border:calc(2px*var(--z)) solid #a8325c;border-radius:calc(4px*var(--z));display:none}#at-repere>i[data-v]{display:block}#at-repere>i.survol{border-color:#d97a9c}
#at-repere>i.fente{border:0;border-radius:4px;background:#a8325c;box-shadow:0 0 0 calc(3px*var(--z)) rgb(168 50 92/25%)}#at-repere>i.fente.dedans{background:rgb(168 50 92/18%)}
#at-repere>i.p{width:calc(14px*var(--z));height:calc(14px*var(--z));margin:calc(-7px*var(--z));border-radius:50%;background:#fff;pointer-events:auto;touch-action:none}#at-repere>i.p::after{content:'';position:absolute;inset:calc(-9px*var(--z))}
#at-repere>i.p[data-p=e]{cursor:ew-resize}#at-repere>i.p[data-p=s]{cursor:ns-resize}#at-repere>i.p[data-p=se]{cursor:nwse-resize}
#at-repere>.vol{position:absolute;left:0;top:0;opacity:.92;filter:drop-shadow(0 10px 18px rgb(22 19 15/35%));will-change:translate}
#at-repere>svg{position:absolute;inset:0;width:100%;height:100%;overflow:visible}#at-repere>svg text{font:700 17px system-ui;paint-order:stroke;stroke:#fff;stroke-width:5px;stroke-linejoin:round}
*{cursor:grab!important}html[data-vol] *{cursor:grabbing!important}[data-choisi]{touch-action:none}[data-parti]{opacity:.25!important}
[data-ecrit]{outline:none;-webkit-user-select:text;user-select:text;cursor:text!important;caret-color:#a8325c!important;min-width:4px}`
  tete.append(st)
  return '<!doctype html>' + copie.outerHTML
}
function ouvrirCalque(html) {
  return new Promise((ok) => {
    calque.hidden = false; calque.style.visibility = 'hidden'
    const d = calque.contentDocument
    d.open(); d.write(html); d.close()
    const liens = [...d.querySelectorAll('link[rel=stylesheet]')]
    const fini = () => { rouvrir(d); calque.style.visibility = ''; ok(d) }
    Promise.race([Promise.all(liens.map((l) => l.sheet ? 0 : new Promise((r) => { l.onload = l.onerror = r }))), new Promise((r) => setTimeout(r, 4000))]).then(() => setTimeout(fini, 60))
  })
}
function rouvrir(d) {
  d.querySelectorAll('[data-modale]').forEach((e) => { try { e.showModal(); e.addEventListener('cancel', (x) => x.preventDefault()) } catch {} })
  d.querySelectorAll('[data-bulle]').forEach((e) => { try { e.popover = 'manual'; e.showPopover() } catch {} })
  d.querySelectorAll('[data-defile]').forEach((e) => { const [y, x] = e.dataset.defile.split(',').map(Number); e.scrollTop = y; e.scrollLeft = x })
}
async function modifier() {
  $('#modifier').disabled = true
  etat.page = nomPage(); etat.route = adresse(); etat.sel = null; etat.passe = []; etat.traits = []; etat.outil = 'choisir'; etat.ouvert = petit.matches ? null : 'blocs'; etat.vide = false; etat.texte = { titre: '', pourquoi: '' }
  etat.origine = new Map()
  etat.mode = 'modifier'; panneau.hidden = false; panneau.innerHTML = ''; cadrer(); entete()
  await new Promise((r) => setTimeout(r, 120))
  { const w = vrai.contentWindow; w.document.querySelectorAll('.lecteur').forEach((l) => l.dispatchEvent(new w.PointerEvent('pointermove', { bubbles: true }))) }
  await new Promise((r) => setTimeout(r, 320))
  etat.avant = photographier(vrai.contentDocument)
  D = await ouvrirCalque(etat.avant)
  repere = D.createElement('div'); repere.id = 'at-repere'; repere.innerHTML = '<svg></svg><i class="survol"></i><i class="choix"></i><i class="p" data-p="e"></i><i class="p" data-p="s"></i><i class="p" data-p="se"></i><i class="fente"></i>'
  D.body.append(repere); repere.popover = 'manual'; repere.showPopover?.()
  traits = repere.querySelector('svg')
  brancher(); taire(true)
  cadre.classList.add('edite')
  $('#modifier').disabled = false
  dessiner(); entete(); cadrer()
}
function revenir() {
  finirEcriture(); prise = null; barre.hidden = true
  etat.mode = 'voir'; etat.sel = null; etat.avant = null; cadre.classList.remove('edite'); calque.hidden = true; panneau.hidden = true; $('#consigne').hidden = true
  D = null; taire(false); cadrer(); entete()
}

/* ---------- Choisir un élément ---------- */
const viser = (el) => { const s = el?.closest?.('svg'); if (s) el = s.closest('button, a, [role=button]') && s.parentElement.children.length === 1 ? s.parentElement : s; return el && el !== D.documentElement && el !== D.body && !repere.contains(el) ? el : null }
const GENRES = { button: 'Bouton', a: 'Lien', input: 'Champ', textarea: 'Champ', select: 'Liste', img: 'Image', svg: 'Icône', video: 'Vidéo', h1: 'Titre', h2: 'Titre', h3: 'Titre', h4: 'Titre', p: 'Texte', span: 'Texte', strong: 'Texte', b: 'Texte', small: 'Texte', label: 'Réglage', li: 'Ligne', ul: 'Liste', ol: 'Liste', nav: 'Menu', header: 'Haut de page', footer: 'Bas de page', aside: 'Colonne', main: 'Page', dialog: 'Fenêtre', table: 'Tableau', tr: 'Ligne', td: 'Case', article: 'Carte', section: 'Partie', form: 'Formulaire' }
const mots = (el) => (el.getAttribute('aria-label') || el.getAttribute('placeholder') || el.getAttribute('alt') || el.innerText || el.textContent || (/^(img|svg|video)$/.test(el.localName) && el.closest('a, button, li, article')?.innerText) || '').trim().replace(/\s+/g, ' ')
const nom = (el) => { const g = el.dataset.nom ?? GENRES[el.localName] ?? (el.children.length ? 'Bloc' : 'Texte'), m = mots(el); return g + (m ? ` « ${m.length > 34 ? m.slice(0, 33) + '…' : m} »` : '') }
function chemin(el) {
  const l = []
  for (let e = el; e && e !== D.body && l.length < 5; e = e.parentElement) { const c = [...e.classList].filter((x) => !/^(svelte-|at-)/.test(x)).slice(0, 3); l.unshift(e.localName + c.map((x) => '.' + x).join('')) }
  return l.join(' > ')
}
const source = (el) => { for (let e = el; e; e = e.parentElement) for (const c of e.classList) if (SOURCES[c]) return SOURCES[c]; return '' }
function placer(i, el) { const r = el?.isConnected && el.getBoundingClientRect(); if (!r?.width) return i.removeAttribute('data-v'); i.dataset.v = ''; i.style.cssText = `left:${r.x - 2}px;top:${r.y - 2}px;width:${r.width + 4}px;height:${r.height + 4}px` }
const EN_BLOC = 'button, a, select, input, textarea, [role=button], [role=switch], [role=tab], .plbls-toggle, .plbls-checkbox'
const enTexte = (el) => /^(inline|contents)$/.test(getComputedStyle(el).display) && el.localName !== 'img'
function unite(cible) {
  let el = viser(cible)
  if (!el) return null
  const bloc = viser(el.closest(EN_BLOC))
  if (bloc) return bloc
  while (enTexte(el) && el.parentElement !== D.body && [...el.parentElement.children].every(enTexte)) el = el.parentElement
  return el
}
function plusGrand() {
  const r = etat.sel.getBoundingClientRect()
  for (let p = viser(etat.sel.parentElement); p; p = viser(p.parentElement)) { const q = p.getBoundingClientRect(); if (q.width > r.width + 4 || q.height > r.height + 4) return choisir(p) }
  dire('C’est le plus grand')
}
function choisir(el) {
  if (etat.sel !== el) { etat.sel?.removeAttribute('data-choisi'); el?.setAttribute('data-choisi', '') }
  etat.sel = el; if (el && !petit.matches && etat.outil === 'choisir') etat.ouvert = 'style'
  if (!el && etat.ouvert === 'style') etat.ouvert = petit.matches ? null : 'blocs'
  placer(repere.querySelector('.survol'), null); dessiner(); reperer()
}
const reperer = () => {
  if (!D) return
  const s = prise || plume ? null : etat.sel, r = s?.isConnected && s.getBoundingClientRect()
  repere.style.setProperty('--z', 1 / +cadre.dataset.k)
  placer(repere.querySelector('.choix'), plume?.el ?? s)
  for (const p of repere.querySelectorAll('.p')) { const v = r?.width && !(p.dataset.p !== 'e' && r.height < 24 / cadre.dataset.k && p.dataset.p !== 'se'); p.toggleAttribute('data-v', !!v); if (v) p.style.cssText = `left:${p.dataset.p === 's' ? r.x + r.width / 2 : r.right}px;top:${p.dataset.p === 'e' ? r.y + r.height / 2 : r.bottom}px` }
  tracer(); suivre()
}
function outiller() {
  const s = etat.sel, r = D && s?.isConnected && !prise && !plume && etat.outil === 'choisir' && s.getBoundingClientRect(), k = +cadre.dataset.k
  barre.hidden = !r?.width
  if (barre.hidden) return
  $('[data-geste=ecrire]', barre).hidden = !textes(s).length; $('[data-geste=image]', barre).hidden = !uneImage(s)
  const X = parseFloat(cadre.style.left), Y = +cadre.dataset.y, bas = petit.matches ? panneau.getBoundingClientRect().top - scene.getBoundingClientRect().top : scene.clientHeight
  const haut = Y + r.top * k - barre.offsetHeight - 14, y = haut > 6 ? haut : Y + r.bottom * k + 20
  barre.style.left = Math.max(6, Math.min(scene.clientWidth - barre.offsetWidth - 6, X + (r.left + r.width / 2) * k - barre.offsetWidth / 2)) + 'px'
  barre.style.top = Math.max(6, Math.min(bas - barre.offsetHeight - 6, y)) + 'px'
}
function brancher() {
  const stop = (e) => { if (plume?.n.contains(e.target)) return e.stopPropagation(); e.preventDefault(); e.stopPropagation() }
  for (const t of ['mousedown', 'mouseup', 'click', 'dblclick', 'submit', 'contextmenu', 'dragstart', 'focusin']) D.addEventListener(t, stop, true)
  D.addEventListener('keydown', (e) => { if (!plume) { clavier(e); return stop(e) } e.stopPropagation(); if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); finirEcriture() } else if (e.key === 'Escape') { e.preventDefault(); finirEcriture(true) } else if (e.key === ' ') { e.preventDefault(); D.execCommand('insertText', false, ' ') } }, true)
  D.addEventListener('keyup', (e) => { if (e.key === ' ') e.preventDefault() }, true)
  D.addEventListener('pointerdown', appuyer, true); D.addEventListener('pointermove', suivreDoigt, true)
  D.addEventListener('pointerup', relacher, true); D.addEventListener('pointercancel', () => { appui = null; if (prise) finir(true) }, true)
  D.addEventListener('scroll', () => requestAnimationFrame(reperer), true)
  calque.contentWindow.addEventListener('resize', reperer)
  repere.addEventListener('pointerdown', poser); repere.addEventListener('pointermove', tirer); repere.addEventListener('pointerup', lacher)
}
function clavier(e) {
  const s = etat.sel, pas = e.shiftKey ? 10 : 1, F = { ArrowLeft: [-pas, 0], ArrowRight: [pas, 0], ArrowUp: [0, -pas], ArrowDown: [0, pas] }[e.key], ctrl = e.ctrlKey || e.metaKey
  if (ctrl && e.key === 'z') annuler()
  else if (e.key === 'Escape') { if (prise) finir(true); else choisir(null) }
  else if (!s) return
  else if (e.key === 'Delete' || e.key === 'Backspace') gestes.retirer()
  else if (ctrl && (e.key === 'd' || e.key === 'c')) gestes.copier()
  else if (e.key === 'Enter') gestes.ecrire()
  else if (F) decaler(s, ...F, s.dataset.at + 'fleches')
  else return
  e.preventDefault()
}

/* ---------- Attraper, glisser, étirer ---------- */
let appui = null, dernier = { t: 0 }
function appuyer(e) {
  if (etat.outil !== 'choisir' || e.button || !e.isPrimary) return
  if (plume) { if (plume.n.contains(e.target)) return; finirEcriture() }
  calque.contentWindow.focus()
  const p = e.target.closest?.('#at-repere > .p')
  if (p) { appui = { etirer: p.dataset.p, x: e.clientX, y: e.clientY, r: etat.sel.getBoundingClientRect(), a: etat.sel.getAttribute('style') }; noter(etat.sel); return repere.setPointerCapture(e.pointerId) }
  const el = unite(e.target)
  appui = { x: e.clientX, y: e.clientY, el, cible: e.target, tient: etat.sel?.contains(e.target), souris: e.pointerType !== 'touch', id: e.pointerId }
}
function suivreDoigt(e) {
  if (prise) return avancer(e.clientX, e.clientY, e.altKey)
  if (appui?.etirer) return etirer(e.clientX - appui.x, e.clientY - appui.y)
  if (!appui) { if (e.pointerType === 'mouse' && etat.outil === 'choisir' && !plume) placer(repere.querySelector('.survol'), unite(e.target)); return }
  if (!appui.el || (!appui.souris && !appui.tient) || Math.hypot(e.clientX - appui.x, e.clientY - appui.y) * cadre.dataset.k < (appui.souris ? 4 : 8)) return
  const el = enveloppe(appui.tient ? etat.sel : appui.el)
  repere.setPointerCapture(appui.id)
  attraper(el, appui.x, appui.y); avancer(e.clientX, e.clientY, e.altKey)
}
function relacher(e) {
  const a = appui; appui = null
  if (prise) return finir()
  if (!a) return
  if (a.etirer) { const s = etat.sel; if (s.getAttribute('style') !== a.a) faire(() => remettre(s, a.a)); dessiner(); return reperer() }
  const deja = a.el && a.el === etat.sel, double = a.souris && dernier.el === a.el && e.timeStamp - dernier.t < 450
  dernier = { el: a.el, t: e.timeStamp }
  if (a.el && (double || (!a.souris && deja))) return ecrireIci(a.el, e.clientX, e.clientY)
  if (!deja) choisir(a.el)
}
const remettre = (el, a) => (a === null ? el.removeAttribute('style') : el.setAttribute('style', a))
function attraper(el, x, y, neuf) {
  const vol = D.createElement('div'); vol.className = 'vol'
  if (neuf) { vol.append(el); vol.style.width = 'max-content'; vol.style.maxWidth = '340px' } else { vol.append(fantome(el)); el.dataset.parti = '' }
  const r = neuf ? null : el.getBoundingClientRect()
  repere.querySelector('.fente').before(vol)
  const v = vol.getBoundingClientRect()
  prise = { el, neuf, vol, dx: neuf ? Math.min(v.width / 2, 60) : x - r.x, dy: neuf ? Math.min(v.height / 2, 24) : y - r.y, w: v.width, h: v.height, r }
  D.documentElement.dataset.vol = ''; placer(repere.querySelector('.survol'), null); consigne(null); reperer(); outiller()
  const tour = () => { if (!prise) return; if (prise.x !== undefined && defiler(D, prise.x, prise.y)) avancer(prise.x, prise.y, prise.alt); requestAnimationFrame(tour) }
  requestAnimationFrame(tour)
}
function avancer(x, y, alt) {
  Object.assign(prise, { x, y, alt }); prise.vol.style.translate = `${x - prise.dx}px ${y - prise.dy}px`
  const f = prise.cible = alt ? null : fente(D, x, y, prise.el, 22 / cadre.dataset.k), i = repere.querySelector('.fente')
  i.toggleAttribute('data-v', !!f && !f.reste); i.classList.toggle('dedans', !!f?.dedans)
  if (f && !f.reste) { const [l, t, w, h] = traitDeFente(f); i.style.cssText = `left:${l}px;top:${t}px;width:${w}px;height:${h}px` }
}
function finir(abandon) {
  const { el, neuf, vol, cible, x, y, dx, dy, w, r } = prise
  prise = null; vol.remove(); delete el.dataset.parti; delete D.documentElement.dataset.vol; repere.querySelector('.fente').removeAttribute('data-v')
  if (!abandon && x !== undefined) {
    if (cible?.reste) dire('Remis à sa place')
    else if (cible && neuf) { replacer(el, cible.parent, cible.suivant); faire(() => el.remove()) }
    else if (cible) bouger(el, cible.parent, cible.suivant)
    else if (!neuf && sousLe(el, x, y) === conteneur(el.parentElement)) decaler(el, x - dx - r.x, y - dy - r.y)
    else detacher(el, x - dx, y - dy, neuf ? w : r.width, x, y)
  }
  choisir(el.isConnected ? el : null)
}
const sousLe = (el, x, y) => { const e = D.elementFromPoint(x, y); return conteneur(el.contains(e) ? el.parentElement : e) ?? D.body }
function decaler(el, x, y, cle) {
  noter(el)
  const a = el.getAttribute('style'), pose = el.dataset.pose, [u = 0, v = 0] = (el.style.translate || '').split(' ').map(parseFloat)
  if (getComputedStyle(el).display === 'inline') el.style.display = 'inline-block'
  el.style.translate = `${Math.round((u || 0) + x)}px ${Math.round((v || 0) + y)}px`; el.dataset.pose = pose ?? 'pres'
  faire(() => { remettre(el, a); pose === undefined ? delete el.dataset.pose : (el.dataset.pose = pose) }, cle)
}
function detacher(el, gx, gy, largeur, x, y) {
  const c = sousLe(el, x, y), ca = c.getAttribute('style'), neuf = !el.isConnected
  const o = noter(el), a = el.getAttribute('style'), pose = el.dataset.pose, p = el.parentElement, s = el.nextElementSibling, lache = !neuf && p !== c && figer(el)
  if (getComputedStyle(c).position === 'static') c.style.position = 'relative'
  c.append(el); if (lache) lache(o)
  for (const [k, v] of Object.entries({ position: 'absolute', margin: '0', translate: 'none', right: 'auto', bottom: 'auto', left: '0px', top: '0px', width: `${Math.round(largeur)}px`, 'box-sizing': 'border-box', 'z-index': '5' })) el.style.setProperty(k, v, 'important')
  const q = el.getBoundingClientRect()
  el.style.setProperty('left', `${Math.round(gx - q.x)}px`, 'important'); el.style.setProperty('top', `${Math.round(gy - q.y)}px`, 'important'); el.dataset.pose = 'libre'
  faire(() => { if (neuf) el.remove(); else { replacer(el, p, s); if (lache) lache(o, true); remettre(el, a) } remettre(c, ca); pose === undefined ? delete el.dataset.pose : (el.dataset.pose = pose) })
}
function etirer(x, y) {
  const s = etat.sel, { etirer: p, r } = appui, image = /^(img|svg|video)$/.test(s.localName)
  const w = Math.max(16, r.width + (p === 's' ? 0 : x)), h = Math.max(12, p === 'se' && image ? w * r.height / r.width : r.height + (p === 'e' ? 0 : y))
  const poser = (k, v) => s.style.setProperty(k, v, 'important')
  if (getComputedStyle(s).display === 'inline') poser('display', 'inline-block')
  poser('box-sizing', 'border-box'); poser('flex', 'none')
  if (p !== 's') { poser('width', `${Math.round(w)}px`); poser('max-width', 'none'); poser('min-width', '0') }
  if (p !== 'e') { poser('height', `${Math.round(h)}px`); poser('max-height', 'none'); poser('min-height', '0') }
  reperer()
}

/* ---------- Écrire dans la page ---------- */
function ecrireIci(el, x, y) {
  const c = x !== undefined && D.caretRangeFromPoint?.(x, y)?.startContainer, l = textes(el), t = l.includes(c) ? c : l[0]
  if (!t) { if (uneImage(el)) return gestes.image(); if (!petit.matches) { etat.ouvert = 'style'; dessiner() } return dire('Pas de texte ici') }
  finirEcriture()
  const n = D.createElement('span'); n.contentEditable = 'plaintext-only'; n.dataset.ecrit = ''; n.textContent = t.data.trim()
  plume = { n, t, el, avant: t.data }
  if (etat.sel !== el) choisir(el)
  t.replaceWith(n); n.focus()
  const s = D.getSelection(); s.selectAllChildren(n)
  n.addEventListener('blur', () => finirEcriture()); n.addEventListener('input', reperer)
  consigne(petit.matches ? 'Écris, puis touche ailleurs' : 'Écris, puis Entrée'); reperer()
}
function finirEcriture(abandon) {
  if (!plume) return
  const { n, t, avant } = plume, v = n.textContent.replace(/\s+/g, ' ')
  plume = null; n.replaceWith(t); consigne(null)
  if (!abandon && v.trim() !== avant.trim()) ecrire(t, avant.match(/^\s*/)[0] + v.trim() + avant.match(/\s*$/)[0])
  dessiner(); reperer()
}

/* ---------- Les changements, tous annulables ---------- */
function faire(defaire, cle) {
  const d = etat.passe.at(-1), t = Date.now()
  if (cle && d?.cle === cle && t - d.t < 1200) d.t = t
  else etat.passe.push({ defaire, cle, t })
  entete(); reperer()
}
function annuler() { finirEcriture(); const p = etat.passe.pop(); if (!p) return; p.defaire(); if (etat.sel && !etat.sel.isConnected) choisir(null); entete(); dessiner(); reperer(); dire('Annulé') }
const noter = (el) => { if (!etat.origine.has(el)) etat.origine.set(el, { style: el.getAttribute('style') ?? '', classe: el.className, nom: nom(el), chemin: chemin(el), source: source(el), textes: null, src: el.getAttribute('src'), indice: el.getAttribute('placeholder'), place: [el.parentElement, el.nextElementSibling], neuf: !!el.closest('[data-neuf]') }); return etat.origine.get(el) }
const replacer = (el, p, s) => p.insertBefore(el, s?.parentElement === p ? s : null)
const SUIT = /^(width|height|inline-size|block-size|perspective-origin|transform-origin|top|left|right|bottom|inset.*|-webkit-.*|margin.*|flex-basis|--.*)$/
function figer(el) {
  const l = [el, ...el.querySelectorAll('*')].slice(0, 80).map((e) => { const c = getComputedStyle(e), v = {}; for (const k of c) if (!SUIT.test(k)) v[k] = c.getPropertyValue(k); return [e, e.getAttribute('style'), v] })
  const w = el.getBoundingClientRect().width
  return (o, defaire) => {
    for (const [e, a, v] of l) {
      if (defaire) { a === null ? e.removeAttribute('style') : e.setAttribute('style', a); continue }
      const c = getComputedStyle(e), m = Object.keys(v).filter((k) => c.getPropertyValue(k) !== v[k])
      for (const k of m) e.style.setProperty(k, v[k])
    }
    if (!defaire && el.getBoundingClientRect().width > w * 1.2) { el.style.boxSizing = 'border-box'; el.style.width = `${Math.ceil(w)}px` }
    o.fige = defaire ? null : el.getAttribute('style')
  }
}
const dansLot = (el) => el.closest('[data-neuf]')
function bouger(el, parent, suivant) {
  if (!parent || el.contains(parent)) return dire('Impossible de le mettre là')
  const o = noter(el), p = el.parentElement, s = el.nextElementSibling, a = el.getAttribute('style'), pose = el.dataset.pose
  if (pose) { for (const k of ['translate', ...(pose === 'libre' ? ['position', 'left', 'top', 'right', 'bottom', 'margin', 'z-index'] : [])]) el.style.removeProperty(k); delete el.dataset.pose }
  const lache = p !== parent && figer(el)
  replacer(el, parent, suivant); el.dataset.bouge = ''
  if (lache) lache(o)
  faire(() => { replacer(el, p, s); if (lache) lache(o, true); remettre(el, a); if (pose) el.dataset.pose = pose }); el.scrollIntoView({ block: 'nearest' }); reperer()
}
const uneImage = (s) => (s.localName === 'img' ? s : s.querySelectorAll('img').length === 1 && !textes(s).length ? s.querySelector('img') : null)
const gestes = {
  ecrire() { ecrireIci(etat.sel) },
  copier() { const e = etat.sel, c = e.cloneNode(true); marquer(c, nom(e).split(' «')[0]); c.dataset.copie = nom(e); e.after(c); faire(() => c.remove()); choisir(c); dire('Copié') },
  retirer() { const e = etat.sel; if (!e) return; noter(e); const p = e.parentElement, s = e.nextElementSibling; e.remove(); choisir(null); faire(() => replacer(e, p, s)); dire('Retiré') },
  autour: plusGrand,
  image() { const f = document.createElement('input'), im = uneImage(etat.sel); f.type = 'file'; f.accept = 'image/*'; f.onchange = () => changerImage(im, f.files[0]); f.click() },
}
function changerImage(im, fichier) { if (!fichier) return; const l = new FileReader(); l.onload = () => { noter(im); const a = im.src; im.removeAttribute('srcset'); im.src = l.result; faire(() => { im.src = a }) }; l.readAsDataURL(fichier) }
function marquer(c, n) { c.removeAttribute('data-at'); c.querySelectorAll('[data-at]').forEach((x) => x.removeAttribute('data-at')); c.querySelectorAll('[id]').forEach((x) => x.removeAttribute('id')); for (const k of ['choisi', 'parti', 'bouge']) delete c.dataset[k]; c.dataset.neuf = ''; c.dataset.nom = n }
function fabriquer(g) {
  const b = BLOCS.find((x) => x.g === g), t = D.createElement('template'); t.innerHTML = b.html
  const c = D.importNode(t.content.firstElementChild, true); marquer(c, b.nom); c.dataset.bloc = b.comp
  return c
}
function ajouter(g) {
  const c = fabriquer(g), s = etat.sel, zone = s?.matches('[data-zone], .at-boite') ? s : !s && (D.querySelector('[data-zone]') ?? D.querySelector('dialog[open] > *') ?? D.querySelector('main') ?? D.body)
  if (zone) zone.append(c)
  else { let e = enveloppe(s); while (e.parentElement !== D.body && !e.parentElement.matches('main, dialog') && enLigne(e.parentElement, e.getBoundingClientRect())) e = e.parentElement; e.after(c) }
  if (petit.matches) etat.ouvert = null
  faire(() => c.remove()); choisir(c); c.scrollIntoView({ block: 'center' }); reperer(); dire(`${c.dataset.nom} : ajouté`)
}
function vider() {
  const z = D.querySelector('dialog[open]') ?? D.querySelector('main') ?? D.body, enfants = [...z.childNodes].filter((x) => x !== repere)
  const f = D.createElement('div'); f.dataset.zone = ''; f.style.cssText = 'display:flex;flex-direction:column;gap:16px;padding:24px;flex:1;overflow:auto;align-items:flex-start'
  enfants.forEach((x) => x.remove()); z.prepend(f); etat.vide = true
  faire(() => { f.remove(); z.prepend(...enfants); etat.vide = false }); choisir(null); etat.ouvert = 'blocs'; dessiner(); reperer()
}
const textes = (el) => { const l = [], w = D.createTreeWalker(el, 4); for (let n; (n = w.nextNode()) && l.length < 12;) if (n.data.trim() && !n.parentElement.closest('style, script')) l.push(n); return l }
const ecrire = (n, v) => { const p = n.parentElement, o = noter(p), a = n.data; (o.textes ??= new Map()).has(n) || o.textes.set(n, a); n.data = v; faire(() => { n.data = a }, n) }
const regler = (el, css, v) => { noter(el); const a = el.getAttribute('style'); v === null ? el.style.removeProperty(css) : el.style.setProperty(css, v, 'important'); if (css === 'border-width' && v) el.style.setProperty('border-style', 'solid'); if ((css === 'gap' || css === 'flex-direction') && !/flex|grid/.test(getComputedStyle(el).display)) el.style.display = 'flex'; faire(() => { a === null ? el.removeAttribute('style') : el.setAttribute('style', a) }, el.dataset.at + css) }
const VARIANTES = [
  ['.plbls-button', 'Style du bouton', [['Noir', ''], ['Contour', 'plbls-button--contour'], ['Discret', 'plbls-button--discret'], ['Lien', 'plbls-button--lien'], ['Rose', 'v-rose'], ['Rouge', 'plbls-button--danger']]],
  ['.v-tag', 'Ton de l’étiquette', [['Neutre', ''], ['Réussi', 'ok'], ['Attention', 'att'], ['Danger', 'dgr'], ['Info', 'info'], ['Rose', 'rose'], ['Noir', 'encre']]],
  ['.v-alert', 'Ton de l’alerte', [['Info', ''], ['Réussi', 'ok'], ['Attention', 'att'], ['Danger', 'dgr']]],
  ['.v-ib', 'Taille', [['Moyen', ''], ['Petit', 'sm'], ['Grand', 'lg']]],
]

/* ---------- Dessiner ---------- */
let cours = null
const ancre = (x, y) => { repere.style.pointerEvents = 'none'; const e = viser(D.elementFromPoint(x, y)); repere.style.pointerEvents = ''; return e }
function poser(e) {
  if (etat.outil !== 'dessiner') return
  e.preventDefault(); e.stopPropagation(); repere.setPointerCapture(e.pointerId)
  if (etat.dessin === 'gomme') { const t = etat.traits.findLast((t) => t.p.some(([x, y]) => { const [dx, dy] = origine(t); return Math.hypot(x + dx - e.clientX, y + dy - e.clientY) < 26 })); if (t) { const i = etat.traits.indexOf(t); etat.traits.splice(i, 1); faire(() => etat.traits.splice(i, 0, t)) } return }
  const a = ancre(e.clientX, e.clientY), r = a?.getBoundingClientRect() ?? { x: 0, y: 0 }
  cours = { o: etat.dessin, c: etat.encre, a, dx: r.x, dy: r.y, p: [[e.clientX - r.x, e.clientY - r.y]], t: '' }
  if (etat.dessin === 'note') { const c = cours; cours = null; return demanderNote(c) }
  etat.traits.push(cours); tracer()
}
function tirer(e) { if (!cours) return; const q = [e.clientX - cours.dx, e.clientY - cours.dy]; cours.o === 'crayon' ? cours.p.push(q) : (cours.p[1] = q); tracer() }
function lacher() { if (!cours) return; const t = cours; cours = null; if (t.p.length < 2) { etat.traits.splice(etat.traits.indexOf(t), 1); return tracer() } faire(() => etat.traits.splice(etat.traits.indexOf(t), 1)) }
const origine = (t) => { const r = t.a?.isConnected && t.a.getBoundingClientRect(); return r && (r.width || r.height) ? [r.x, r.y] : [t.dx, t.dy] }
const fleche = ([a, b], [c, d]) => { const k = Math.atan2(d - b, c - a), p = (o) => `${c - 18 * Math.cos(k + o)} ${d - 18 * Math.sin(k + o)}`; return `M${a} ${b}L${c} ${d}M${p(0.5)}L${c} ${d}L${p(-0.5)}` }
function tracer() {
  if (!traits) return
  traits.innerHTML = etat.traits.map((t) => {
    const [x, y] = origine(t), p = t.p.map(([a, b]) => [a + x, b + y])
    if (t.o === 'note') return `<text x="${p[0][0]}" y="${p[0][1]}" fill="${t.c}">${ech(t.t)}</text>`
    const d = t.o === 'crayon' ? 'M' + p.map((q) => q.map((v) => v.toFixed(1)).join(' ')).join('L') : !p[1] ? '' : t.o === 'fleche' ? fleche(...p) : `M${p[0]}H${p[1][0]}V${p[1][1]}H${p[0][0]}Z`
    return `<path d="${d}" fill="none" stroke="${t.c}" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/>`
  }).join('')
}
function demanderNote(c) {
  ouvrirTiroir(`<div class="tete"><h2 id="tiroir-titre">Ta note</h2></div><form class="r"><input id="note" aria-label="Texte de la note" autocomplete="off" placeholder="Plus gros ici"><div class="bas"><button type="button" data-fermer>Annuler</button><button class="noir">Poser la note</button></div></form>`)
  $('form', tiroir).onsubmit = (e) => { e.preventDefault(); c.t = $('#note').value.trim(); tiroir.close(); if (c.t) { etat.traits.push(c); faire(() => etat.traits.splice(etat.traits.indexOf(c), 1)) } }
  $('#note').focus()
}

/* ---------- Le panneau ---------- */
const FL = { ecrire: 'M4 20h4L19 9l-4-4L4 16zM13 7l4 4', copier: 'M8 8h12v12H8zM4 16V4h12', retirer: 'M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13', autour: 'M8 8h8v8H8zM3 7V3h4M17 3h4v4M21 17v4h-4M7 21H3v-4', image: 'M4 5h16v14H4zM4 16l5-5 4 4 2-2 5 5', blocs: 'M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM16.5 13v7M13 16.5h7', style: 'M4 7h9M17 7h3M4 17h3M11 17h9M15 5v4M9 15v4', dessin: 'M4 19c4-1 3-6 7-6s2 5 6 4M14 9l5-5 2 2-5 5z' }
barre.innerHTML = [['ecrire', 'Écrire'], ['image', 'Changer l’image'], ['autour', 'Plus grand'], ['copier', 'Copier'], ['retirer', 'Retirer']].map(([g, t]) => `<button data-geste="${g}" aria-label="${t}" title="${t}">${icone(FL[g])}<span>${t}</span></button>`).join('')
barre.addEventListener('pointerdown', (e) => e.preventDefault())
barre.addEventListener('click', (e) => { const g = e.target.closest('button')?.dataset.geste; if (g) gestes[g]() })
function consigne(t) { $('#consigne').hidden = !t; $('#consigne').textContent = t ?? '' }
function dessiner() {
  if (etat.mode !== 'modifier' || !D) return
  repere.classList.toggle('dessine', etat.outil === 'dessiner')
  const s = etat.sel, o = etat.outil === 'dessiner' ? 'dessin' : etat.ouvert
  let h = `<div class="modes" role="group" aria-label="Outils">${[['blocs', 'Blocs'], ['style', 'Style'], ['dessin', 'Dessin']].map(([k, n]) => `<button data-volet="${k}" aria-pressed="${o === k}">${icone(FL[k])}${n}</button>`).join('')}</div>`
  if (!plume) consigne(null)
  if (o === 'dessin') {
    h += `<div class="puces" role="group" aria-label="Outil">${[['crayon', 'Crayon'], ['fleche', 'Flèche'], ['cadre', 'Cadre'], ['note', 'Note'], ['gomme', 'Gomme']].map(([k, n]) => `<button data-dessin="${k}" aria-pressed="${etat.dessin === k}">${n}</button>`).join('')}</div><div class="couleurs" role="group" aria-label="Couleur">${[['#c02a2a', 'Rouge'], ['#1f5fa8', 'Bleu'], ['#16130f', 'Noir']].map(([c, n]) => `<button data-encre="${c}" aria-label="${n}" aria-pressed="${etat.encre === c}" style="background:${c}"></button>`).join('')}</div>`
    if (!etat.traits.length) consigne('Dessine directement sur la page')
  } else {
    if (o === 'blocs') h += `<p class="aide">${petit.matches ? 'Touche un bloc pour l’ajouter, puis glisse-le où tu veux.' : 'Glisse un bloc sur la page.'}</p>${choixBlocs()}<button data-geste="vider">Repartir d’une page vide</button>`
    if (o === 'style') h += s ? `<h3>${ech(nom(s))}</h3>${contenu(s)}${reglages(s)}` : '<p class="aide">Choisis d’abord un élément sur la page.</p>'
    if (!etat.passe.length && !s && !plume) consigne(petit.matches ? 'Touche un élément, puis glisse-le' : 'Glisse un élément pour le déplacer, double-clique pour écrire')
  }
  const y = panneau.scrollTop; panneau.innerHTML = h; panneau.scrollTop = panneau.dataset.o === String(o) ? y : 0; panneau.dataset.o = o
  apercus(); suivre()
}
function contenu(s) {
  const ch = s.matches('input, textarea') ? s : s.querySelector('input:not([type=checkbox]):not([type=radio]), textarea')
  return ch ? `<label class="r">Texte dans le champ<input data-indice value="${ech(ch.getAttribute('placeholder'))}"></label>` : ''
}
const calcule = (s, css) => getComputedStyle(s).getPropertyValue(css)
function reglages(s) {
  let h = ''
  for (const [sel, t, l] of VARIANTES) if (s.matches(sel)) h += `<div class="r">${t}<div class="puces">${l.map(([n, c]) => `<button data-variante="${c}" data-parmi="${l.map((x) => x[1]).filter(Boolean).join(' ')}" aria-pressed="${c ? s.classList.contains(c) : !l.some((x) => x[1] && s.classList.contains(x[1]))}">${n}</button>`).join('')}</div></div>`
  return h + STYLES.map(([t, l]) => `<details data-style="${t}" ${(etat.styles ?? 'Texte') === t ? 'open' : ''}><summary>${t}</summary><div>${l.map((r) => champ(s, r)).join('')}</div></details>`).join('') + `<details data-style="css" ${etat.styles === 'css' ? 'open' : ''}><summary>Écrire du CSS</summary><div><textarea data-libre aria-label="CSS libre" placeholder="transform: rotate(-2deg)">${ech(s.dataset.libre)}</textarea></div></details>`
}
function champ(s, r) {
  const v = calcule(s, r.css), mis = s.style.getPropertyValue(r.css)
  if (r.type === 'nb') { const n = parseFloat(v), x = Number.isFinite(n) ? (r.css === 'line-height' ? n / parseFloat(calcule(s, 'font-size')) : n) : r.dep; return `<label class="r"><span>${r.nom}<em>${Math.round(x * 10) / 10}${r.u}</em></span><input type="range" data-css="${r.css}" data-u="${r.u}" min="${r.min}" max="${r.max}" step="${r.pas}" value="${x}"></label>` }
  if (r.type === 'coul') return `<div class="r">${r.nom}<div class="couleurs">${COULEURS.map(([n, c]) => `<button data-css="${r.css}" data-v="${c}" aria-label="${n}" title="${n}" aria-pressed="${mis === c}" style="background:${calcule(D.documentElement, c.slice(4, -1)) || c}"></button>`).join('')}<input type="color" data-css="${r.css}" aria-label="Autre couleur" title="Autre couleur"></div></div>`
  return `<div class="r">${r.nom}<div class="puces">${r.vals.map(([c, n]) => `<button data-css="${r.css}" data-v="${c}" aria-pressed="${mis ? mis === c : v === c}">${n}</button>`).join('')}</div></div>`
}
const FAMILLES = [...new Set(BLOCS.map((b) => b.famille))]
function choixBlocs() {
  const q = plat(etat.cherche ?? ''), l = BLOCS.filter((b) => !q || plat(b.nom + ' ' + b.famille + ' ' + b.comp).includes(q))
  return `<input data-cherche type="search" aria-label="Chercher un bloc" placeholder="Chercher un bloc" value="${ech(etat.cherche)}">${FAMILLES.map((f) => { const m = l.filter((b) => b.famille === f); return m.length ? `<h3>${f}</h3><div class="tuiles">${m.map((b) => `<button data-bloc="${b.g}"><span class="vue" data-g="${b.g}"></span>${ech(b.nom)}</button>`).join('')}</div>` : '' }).join('') || '<p class="aide">Aucun bloc de ce nom.</p>'}`
}
function apercus() {
  const v = $$('.vue', panneau); if (!v.length) return
  const css = [...D.querySelectorAll('link[rel=stylesheet]')].map((l) => l.sheet)
  if (!etat.feuille) { const f = new CSSStyleSheet(); let t = ''; for (const s of css) try { for (const r of s.cssRules) if (r.type !== 3) t += r.cssText + '\n' } catch {} f.replaceSync(t.replace(/:root\b|\bhtml\b/g, ':host') + CSS_BLOCS.replaceAll('[data-neuf]', '.b') + ':host{display:grid;align-items:center;height:84px;min-height:0!important;padding:8px;overflow:hidden;border-radius:14px;background:var(--papier);box-shadow:inset 0 0 0 1px var(--trait);pointer-events:none;font:16px/1.4 var(--f-texte);color:var(--encre)}.b{zoom:.6}.at-boite{display:flex;flex-direction:column;gap:12px;min-height:44px}.b :is(h1,h2,h3,p){margin:0}'); etat.feuille = f }
  for (const e of v) { const r = e.attachShadow({ mode: 'open' }); r.adoptedStyleSheets = [etat.feuille]; r.innerHTML = `<div class="b">${BLOCS.find((b) => b.g === e.dataset.g).html}</div>` }
}
let tuile = null
const dansLaPage = (e) => { const r = cadre.getBoundingClientRect(), k = +cadre.dataset.k, q = scene.getBoundingClientRect(); return { x: (e.clientX - r.x) / k, y: (e.clientY - r.y) / k, dedans: e.clientX > q.left && e.clientX < q.right && e.clientY > q.top && e.clientY < q.bottom } }
panneau.addEventListener('pointerdown', (e) => { const b = e.target.closest('[data-bloc]'); if (b && e.pointerType !== 'touch' && !e.button) tuile = { g: b.dataset.bloc, n: b.textContent, x: e.clientX, y: e.clientY } })
panneau.addEventListener('pointermove', (e) => {
  if (!tuile || (!tuile.vole && Math.hypot(e.clientX - tuile.x, e.clientY - tuile.y) < 5)) return
  if (!tuile.vole) { tuile.vole = true; panneau.setPointerCapture(e.pointerId); etiquette.textContent = tuile.n; document.body.dataset.vol = '' }
  const p = dansLaPage(e)
  etiquette.hidden = p.dedans; etiquette.style.translate = `${e.clientX + 12}px ${e.clientY + 12}px`
  if (p.dedans) { if (!prise) attraper(fabriquer(tuile.g), p.x, p.y, true); prise.vol.hidden = false; avancer(p.x, p.y, e.altKey) }
  else if (prise) { prise.vol.hidden = true; prise.x = undefined; repere.querySelector('.fente').removeAttribute('data-v') }
})
const lacherTuile = (abandon) => { const t = tuile; tuile = null; etiquette.hidden = true; delete document.body.dataset.vol; if (t?.vole) { etat.vientDeGlisser = true; setTimeout(() => { etat.vientDeGlisser = false }) } if (t && prise) finir(abandon) }
panneau.addEventListener('pointerup', () => lacherTuile()); panneau.addEventListener('pointercancel', () => lacherTuile(true))
panneau.addEventListener('dragstart', (e) => e.preventDefault())
panneau.addEventListener('click', (e) => {
  if (etat.vientDeGlisser) return
  const b = e.target.closest('button, summary'); if (!b) return
  const d = b.dataset
  if (b.localName === 'summary') { etat.styles = b.parentElement.open ? '' : b.parentElement.dataset.style; return }
  if (d.volet) {
    finirEcriture()
    const meme = petit.matches && (d.volet === 'dessin' ? etat.outil === 'dessiner' : etat.outil === 'choisir' && etat.ouvert === d.volet)
    etat.outil = d.volet === 'dessin' && !meme ? 'dessiner' : 'choisir'; etat.ouvert = d.volet === 'dessin' ? (petit.matches ? null : 'blocs') : meme ? null : d.volet
    if (d.volet === 'dessin') choisir(null)
    dessiner(); reperer()
  }
  else if (d.dessin) { etat.dessin = d.dessin; dessiner() } else if (d.encre) { etat.encre = d.encre; dessiner() }
  else if (d.bloc) ajouter(d.bloc)
  else if (d.geste === 'vider') vider()
  else if ('variante' in d) { const s = etat.sel, a = s.className; noter(s); s.classList.remove(...d.parmi.split(' ')); if (d.variante) s.classList.add(d.variante); faire(() => { s.className = a }); dessiner() }
  else if (d.css) { regler(etat.sel, d.css, b.getAttribute('aria-pressed') === 'true' ? null : d.v); dessiner() }
})
const LIBRE = (t) => t.split(';').map((d) => d.trim()).filter((d) => /^[a-z-]+\s*:\s*[^{}<>]+$/i.test(d) && !/url\s*\(|expression|@import|position\s*:\s*fixed|javascript/i.test(d))
panneau.addEventListener('input', (e) => {
  const i = e.target, d = i.dataset, s = etat.sel
  if ('indice' in d) { const c = s.matches('input, textarea') ? s : s.querySelector('input:not([type=checkbox]):not([type=radio]), textarea'); noter(c); const a = c.placeholder; c.placeholder = i.value; faire(() => { c.placeholder = a }, c) }
  else if ('cherche' in d) { etat.cherche = i.value; dessiner(); const n = $('[data-cherche]', panneau); n.focus(); n.setSelectionRange(n.value.length, n.value.length) }
  else if ('libre' in d) { noter(s); const a = s.getAttribute('style'), b = s.dataset.libre ?? ''; for (const r of LIBRE(b)) s.style.removeProperty(r.split(':')[0].trim()); s.dataset.libre = i.value; for (const r of LIBRE(i.value)) { const [k, ...v] = r.split(':'); s.style.setProperty(k.trim(), v.join(':').trim()) } faire(() => { s.dataset.libre = b; a === null ? s.removeAttribute('style') : s.setAttribute('style', a) }, s.dataset.at + 'libre') }
  else if (d.css) { regler(s, d.css, i.value + (d.u ?? '')); const em = i.closest('label')?.querySelector('em'); if (em) em.textContent = i.value + d.u }
})

/* ---------- Ce qui a changé ---------- */
const propre = (el) => { const c = el.cloneNode(true); for (const x of [c, ...c.querySelectorAll('*')]) for (const a of [...x.attributes]) if (/^data-(at|neuf|nom|bouge|bloc|copie|libre|defile|choisi|parti|pose)$/.test(a.name)) x.removeAttribute(a.name); return c.outerHTML.replace(/src="(data|blob):[^"]*"/g, 'src="(image)"') }
const voisin = (el) => { const p = el.previousElementSibling, n = el.nextElementSibling; return p ? `après ${nom(p)}` : n && n !== repere ? `avant ${nom(n)}` : `dans ${nom(el.parentElement)}` }
const ecart = (el) => { const [x = 0, y = 0] = el.style.translate.split(' ').map(parseFloat); return [x && `de ${Math.abs(x)} px vers la ${x > 0 ? 'droite' : 'gauche'}`, y && `de ${Math.abs(y)} px vers le ${y > 0 ? 'bas' : 'haut'}`].filter(Boolean).join(' et ') }
function changements() {
  const l = []
  if (etat.vide) l.push({ t: 'La page repart de zéro', d: 'Tout le contenu d’avant est retiré.' })
  for (const [el, o] of etat.origine) {
    const lieu = `${o.chemin}${o.source ? ` (${o.source})` : ''}`
    if (!el.isConnected) { if (!o.neuf && ![...etat.origine].some(([x, y]) => x !== el && !x.isConnected && !y.neuf && x.contains(el)) && !etat.vide) l.push({ t: `Retirer ${o.nom}`, d: lieu }); continue }
    if (dansLot(el)) continue
    const bouge = el.dataset.bouge !== undefined && (el.parentElement !== o.place[0] || el.nextElementSibling !== o.place[1])
    if (bouge) l.push({ t: `Déplacer ${o.nom} ${voisin(el)}`, d: lieu })
    for (const [n, a] of o.textes ?? []) if (n.data !== a) l.push({ t: `Écrire « ${n.data.trim()} » à la place de « ${a.trim()} »`, d: lieu })
    const base = (o.fige ?? o.style).split(';').map((x) => x.trim()), pose = el.dataset.pose
    if (pose) l.push(pose === 'libre' ? { t: `Poser ${o.nom} dans ${nom(el.parentElement)}`, d: lieu, code: `left: ${el.style.left}; top: ${el.style.top}` } : { t: `Déplacer ${o.nom} ${ecart(el)}`, d: lieu, code: `translate: ${el.style.translate}` })
    const neuves = (el.getAttribute('style') ?? '').split(';').map((x) => x.trim()).filter((x) => x && !base.includes(x) && !(pose && /^(translate|position|left|top|right|bottom|inset|margin|z-index|display: inline-block)\b/.test(x)) && !(pose === 'libre' && /^(width|box-sizing)/.test(x)))
    if (neuves.length) l.push({ t: `${neuves.every((x) => /^(width|height|flex|box-sizing|display|m(ax|in)-(width|height))\b/.test(x)) ? 'Changer la taille' : 'Changer le style'} de ${o.nom}`, d: lieu, code: neuves.join('; ').replaceAll(' !important', '') })
    if (el.className !== o.classe && typeof el.className === 'string') l.push({ t: `Changer la variante de ${o.nom}`, d: lieu, code: `class="${el.className.replace(/ ?svelte-\w+/g, '')}"` })
    if ((el.getAttribute('src') ?? '') !== (o.src ?? '')) l.push({ t: `Remplacer l’image ${o.nom}`, d: lieu })
    if ((el.getAttribute('placeholder') ?? '') !== (o.indice ?? '')) l.push({ t: `Écrire « ${el.placeholder} » dans ${o.nom}`, d: lieu })
  }
  for (const el of D.querySelectorAll('[data-neuf]')) if (!el.parentElement.closest('[data-neuf]')) l.push({ t: `Ajouter ${nom(el)} ${voisin(el)}`, d: `${el.dataset.copie ? 'Copie de ' + el.dataset.copie : 'Bloc ' + (el.dataset.bloc ?? '')}, dans ${chemin(el.parentElement)}${source(el.parentElement) ? ` (${source(el.parentElement)})` : ''}`, code: propre(el) })
  const NOMS = { crayon: 'Trait', fleche: 'Flèche', cadre: 'Cadre', note: 'Note' }
  for (const t of etat.traits) { const b = t.p.at(-1), [x, y] = origine(t), v = t.o === 'fleche' && ancre(b[0] + x, b[1] + y); l.push({ t: `${NOMS[t.o]}${t.t ? ` « ${t.t} »` : ''} sur ${t.a ? nom(t.a) : 'la page'}${v ? `, vers ${nom(v)}` : ''}`, d: t.a ? chemin(t.a) + (source(t.a) ? ` (${source(t.a)})` : '') : '' }) }
  return l
}
function rapport(i) {
  const APPAREIL = { ordi: 'ordinateur', tel: 'téléphone' }
  return `# ${i.titre}\n\nPage : ${i.page}, ${i.route}, vue sur ${APPAREIL[i.taille]} (${i.dim} px)\n${i.pourquoi ? `Pourquoi : ${i.pourquoi}\n` : ''}\n## Ce qui change\n\n${i.liste.map((c, n) => `${n + 1}. ${c.t}\n   Où : ${c.d}${c.code ? `\n   \`\`\`\n   ${c.code}\n   \`\`\`` : ''}`).join('\n')}\n${i.dessin ? `\n## Dessin par-dessus la page\n\n\`\`\`svg\n${i.dessin}\n\`\`\`\n` : ''}`
}

/* ---------- Les tiroirs ---------- */
function ouvrirTiroir(h) { tiroir.innerHTML = h; if (!tiroir.open) tiroir.showModal(); tiroir.scrollTop = 0 }
tiroir.addEventListener('click', (e) => { if (e.target === tiroir || e.target.closest('[data-fermer]')) tiroir.close() })
const croix = `<button data-fermer aria-label="Fermer">${icone('M6 6l12 12M18 6 6 18')}</button>`
function accueil() {
  ouvrirTiroir(`<div class="tete"><h2 id="tiroir-titre">Une idée pour Plbls ?</h2>${croix}</div><p>Voici une copie de Plbls. Tout y est inventé : tu peux te promener et tout toucher, rien ne change pour de vrai.</p><ol class="pas"><li><span><b>Va sur la page</b> que tu veux changer, comme d’habitude.</span></li><li><span><b>Appuie sur Modifier</b>, puis attrape un élément et glisse-le où tu veux. Double-clique sur un texte pour l’écrire.</span></li><li><span><b>Envoie</b> ton idée avec un mot pour l’expliquer.</span></li></ol><div class="bas">${etat.idees.length ? '<button data-idees>Mes idées envoyées</button>' : ''}<button class="noir" data-fermer autofocus>C’est parti</button></div>`)
}
function listePages(q = '') {
  const f = plat(q)
  const h = PAGES.map((g, i) => { const l = g.pages.map((p, j) => [p, j]).filter(([p]) => !f || plat(g.nom + ' ' + p.n).includes(f)); return l.length ? `<div><h3>${g.nom}</h3><div class="groupe">${l.map(([p, j]) => `<button data-page="${i},${j}" ${p.h === adresse() && p.scene === etat.scene && (p.profil ?? 'commun') === etat.profil && (p.app ?? 'plbls') === etat.app ? 'aria-pressed="true"' : ''}>${ech(p.n)}</button>`).join('')}</div></div>` : '' }).join('') || '<p class="aide">Aucune page de ce nom.</p>'
  if (tiroir.open && $('#cherche-page')) return void ($('#liste-pages').innerHTML = h)
  ouvrirTiroir(`<div class="tete"><h2 id="tiroir-titre">Toutes les pages</h2>${croix}</div><input id="cherche-page" type="search" aria-label="Chercher une page" placeholder="Chercher une page"><div id="liste-pages" style="display:grid;gap:18px">${h}</div><div class="bas"><button data-aide>Comment ça marche</button>${etat.idees.length ? `<button data-idees>Idées envoyées (${etat.idees.length})</button>` : ''}</div>`)
  $('#cherche-page').oninput = (e) => listePages(e.target.value)
}
function envoi() {
  finirEcriture()
  const l = changements()
  if (!l.length) return ouvrirTiroir(`<div class="tete"><h2 id="tiroir-titre">Rien n’a changé</h2>${croix}</div><p>Glisse un élément de la page, change son texte ou dessine par-dessus.</p><div class="bas"><button data-quitter>Quitter sans rien changer</button><button class="noir" data-fermer>Continuer</button></div>`)
  ouvrirTiroir(`<div class="tete"><h2 id="tiroir-titre">Envoyer ton idée</h2>${croix}</div><form style="display:grid;gap:14px"><label class="r">En quelques mots<input id="idee-titre" required maxlength="90" autocomplete="off" placeholder="Voir qui vient à la soirée" value="${ech(etat.texte.titre)}"></label><label class="r">Pourquoi ce serait mieux<textarea id="idee-pourquoi" placeholder="On verrait tout de suite qui vient.">${ech(etat.texte.pourquoi)}</textarea></label><h3>Ce que tu changes (${l.length})</h3><ul class="liste">${l.map((c) => `<li>${ech(c.t)}</li>`).join('')}</ul><div class="bas"><button type="button" data-quitter>Tout abandonner</button><button type="button" data-fermer>Continuer à modifier</button><button class="noir">Envoyer</button></div></form>`)
  $('#idee-titre').oninput = (e) => { etat.texte.titre = e.target.value }; $('#idee-pourquoi').oninput = (e) => { etat.texte.pourquoi = e.target.value }
  $('form', tiroir).onsubmit = (e) => {
    e.preventDefault()
    void envoyer(l, $('.noir', tiroir))
  }
}
async function images() {
  const [w, h] = [parseInt(cadre.style.width, 10), parseInt(cadre.style.height, 10)], base = D.baseURI, css = await stylesDe(D)
  D.querySelectorAll('[data-defile]').forEach((e) => delete e.dataset.defile)
  D.querySelectorAll('*').forEach((e) => { if (e.scrollTop || e.scrollLeft) e.dataset.defile = `${e.scrollTop},${e.scrollLeft}` })
  const avant = new DOMParser().parseFromString(etat.avant, 'text/html').documentElement
  return [await imageDe(avant, css, w, h, base), await imageDe(D.documentElement, css, w, h, base)]
}
const attentes = new Map()
let numero = 0
addEventListener('message', (e) => { if (e.source === parent && e.data?.atelier === 'reponse') { attentes.get(e.data.numero)?.(e.data); attentes.delete(e.data.numero) } })
const transmettre = (idee) => new Promise((ok) => {
  const n = ++numero
  if (parent === window) return ok({ ok: false, erreur: 'Ouvre l’Atelier depuis Plbls pour envoyer ton idée.' })
  attentes.set(n, ok)
  parent.postMessage({ atelier: 'idee', numero: n, idee }, '*')
  setTimeout(() => { if (attentes.delete(n)) ok({ ok: false, erreur: 'Plbls ne répond pas.' }) }, 90000)
})
async function envoyer(liste, bouton) {
  bouton.disabled = true; bouton.textContent = 'Envoi…'
  $('#envoi-erreur')?.remove()
  const i = { titre: etat.texte.titre.trim(), pourquoi: etat.texte.pourquoi.trim(), page: etat.page, route: etat.route, taille: etat.taille, dim: `${parseInt(cadre.style.width, 10)} × ${parseInt(cadre.style.height, 10)}`, liste, dessin: etat.traits.length ? traits.outerHTML.replace(/ xmlns="[^"]*"/, '') : '', date: Date.now() }
  const captures = await Promise.race([images(), new Promise((ok) => setTimeout(ok, 25000, []))]).catch((e) => { console.warn(e); return [] })
  const r = await transmettre({ titre: i.titre, pourquoi: i.pourquoi, page: i.page, adresse: i.route, vue: `${i.taille === 'tel' ? 'téléphone' : 'ordinateur'}, ${i.dim} px`, changements: liste.map((c) => c.t), rapport: rapport(i), images: captures })
  if (!r.ok) {
    bouton.disabled = false; bouton.textContent = 'Réessayer'
    bouton.closest('.bas').insertAdjacentHTML('beforebegin', `<p id="envoi-erreur" role="alert">${ech(r.erreur)} Ton idée est toujours là, rien n’est perdu.</p>`)
    return
  }
  etat.idees.unshift(i); etat.idees.splice(20); memoire.garder('idees', etat.idees)
  revenir(); recue(0, true)
}
function idees() { ouvrirTiroir(`<div class="tete"><h2 id="tiroir-titre">Idées envoyées</h2>${croix}</div><div class="groupe" style="grid-template-columns:1fr">${etat.idees.map((i, n) => `<button data-idee="${n}">${ech(i.titre)}, ${ech(i.page)}</button>`).join('')}</div>`) }
function recue(n, neuve) {
  const i = etat.idees[n]
  ouvrirTiroir(`<div class="tete"><h2 id="tiroir-titre">${neuve ? 'Merci, c’est envoyé' : ech(i.titre)}</h2>${croix}</div><p class="aide">Tu peux suivre ton idée dans Paramètres, Signalements. Voici ce qui est parti :</p><ul class="liste">${i.liste.map((c) => `<li>${ech(c.t)}</li>`).join('')}</ul><div class="bas"><button data-idees>Toutes mes idées</button><button class="noir" data-fermer>Fermer</button></div>`)
}
tiroir.addEventListener('click', (e) => {
  const b = e.target.closest('button'); if (!b) return
  if (b.dataset.page) { const [i, j] = b.dataset.page.split(','); aller(PAGES[i].pages[j]) }
  else if ('aide' in b.dataset) accueil()
  else if ('idees' in b.dataset) idees()
  else if (b.dataset.idee) recue(+b.dataset.idee)
  else if ('quitter' in b.dataset) { tiroir.close(); revenir() }
})

$('#quitter').onclick = () => parent.postMessage({ atelier: 'quitter' }, '*')
$('#pages').onclick = () => listePages()
$('#modifier').onclick = () => (etat.mode === 'voir' ? modifier() : envoi())
$('#annuler').onclick = annuler
$('#taille').onclick = (e) => { const b = e.target.closest('button'); if (b) { etat.taille = petit.matches && scene.clientWidth <= 420 ? (etat.taille === 'tel' ? 'ordi' : 'tel') : b.dataset.t; cadrer(); entete() } }
addEventListener('keydown', (e) => { if (etat.mode === 'modifier' && D && !tiroir.open && !plume && !/INPUT|TEXTAREA|BUTTON|SUMMARY/.test(document.activeElement?.tagName)) clavier(e) })
cadrer(); entete(); charger()
if (parent !== window) parent.postMessage({ atelier: 'ouvert' }, '*')
if (!memoire.lire('vu')) { accueil(); memoire.garder('vu', 1) }
