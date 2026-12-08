import { ctxmenu, type MenuItem } from '@plbls/ui-svelte'
import { notify } from '../../../../web/estompe/src/lib/ui'

type Entree = MenuItem & { kbd?: string }

const TEXTE = /^(text|search|url|email|tel|password|number)$/

export type Cible = { champ: HTMLInputElement | HTMLTextAreaElement | HTMLElement | null; lien: string | null; selection: string }

function champDe(t: Element): Cible['champ'] {
  const c = t.closest('input, textarea, [contenteditable]:not([contenteditable="false"])') as HTMLElement | null
  if (!c) return null
  if (c instanceof HTMLInputElement) return TEXTE.test(c.type) && !c.disabled ? c : null
  if (c instanceof HTMLTextAreaElement) return c.disabled ? null : c
  return c.isContentEditable ? c : null
}

function selectionDe(champ: Cible['champ']): string {
  if (champ instanceof HTMLInputElement || champ instanceof HTMLTextAreaElement) {
    try { return champ.value.slice(champ.selectionStart ?? 0, champ.selectionEnd ?? 0) } catch { return '' }
  }
  return getSelection()?.toString() ?? ''
}

export function cibleDe(t: Element): Cible {
  const champ = champDe(t)
  const a = t.closest('a[href]') as HTMLAnchorElement | null
  const lien = a && /^(https?:|mailto:|tel:)/i.test(a.getAttribute('href') ?? '') ? a.href : null
  return { champ, lien, selection: selectionDe(champ) }
}

const lectureSeule = (c: Cible['champ']) => (c instanceof HTMLInputElement || c instanceof HTMLTextAreaElement) && c.readOnly
const masque = (c: Cible['champ']) => c instanceof HTMLInputElement && c.type === 'password'

function copier(texte: string) {
  void navigator.clipboard.writeText(texte).catch((e) => notify.error(e, 'Copie impossible'))
}

function commande(champ: HTMLElement, nom: string) {
  champ.focus()
  document.execCommand(nom)
}

async function coller(champ: HTMLElement) {
  try {
    const texte = await navigator.clipboard.readText()
    champ.focus()
    if (texte) document.execCommand('insertText', false, texte)
  } catch {
    notify.info('Collage impossible depuis le menu : utilise Ctrl+V.')
  }
}

async function ouvrir(url: string) {
  const { openUrl } = await import('@tauri-apps/plugin-opener')
  await openUrl(url).catch((e) => notify.error(e, 'Ouverture du lien impossible'))
}

export function entrees(c: Cible): Entree[] {
  const liste: Entree[] = []
  if (c.lien) {
    const mail = c.lien.startsWith('mailto:')
    liste.push({ label: 'Ouvrir dans le navigateur', run: () => void ouvrir(c.lien!) })
    liste.push({ label: mail ? 'Copier l’adresse' : 'Copier le lien', run: () => copier(mail ? c.lien!.slice(7) : c.lien!) })
  }
  const champ = c.champ
  if (champ) {
    const modifiable = !lectureSeule(champ)
    const debut = liste.length
    if (modifiable) liste.push({ label: 'Annuler', kbd: 'Ctrl+Z', run: () => commande(champ, 'undo') })
    if (c.selection && modifiable && !masque(champ)) liste.push({ label: 'Couper', kbd: 'Ctrl+X', run: () => commande(champ, 'cut') })
    if (c.selection && !masque(champ)) liste.push({ label: 'Copier', kbd: 'Ctrl+C', run: () => commande(champ, 'copy') })
    if (modifiable) liste.push({ label: 'Coller', kbd: 'Ctrl+V', run: () => void coller(champ) })
    liste.push({ label: 'Tout sélectionner', kbd: 'Ctrl+A', run: () => commande(champ, 'selectAll') })
    if (debut && liste.length > debut) liste[debut].sep = true
  } else if (c.selection) {
    liste.push({ label: 'Copier', kbd: 'Ctrl+C', sep: liste.length > 0, run: () => copier(c.selection) })
  }
  return liste
}

function position(e: MouseEvent, t: Element) {
  if (e.button >= 0 && (e.clientX || e.clientY)) return { x: e.clientX, y: e.clientY }
  const r = t.getBoundingClientRect()
  return { x: r.left, y: r.bottom }
}

export function remplacerMenusNatifs(cible: Window = window) {
  const ouvrirMenu = (e: MouseEvent) => {
    if (e.defaultPrevented || !(e.target instanceof Element)) return
    e.preventDefault()
    const c = cibleDe(e.target)
    const items = entrees(c)
    if (items.length) ctxmenu.at = { ...position(e, e.target), items, opener: c.champ ?? undefined }
  }
  cible.addEventListener('contextmenu', ouvrirMenu)
  return () => cible.removeEventListener('contextmenu', ouvrirMenu)
}
