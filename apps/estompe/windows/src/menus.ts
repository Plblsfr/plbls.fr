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

export function cibleDe(t: Element): Cible {
  const champ = champDe(t)
  const a = t.closest('a[href]') as HTMLAnchorElement | null
  const lien = a && /^(https?:|mailto:|tel:)/i.test(a.getAttribute('href') ?? '') ? a.href : null
  return { champ, lien, selection: champ ? '' : (getSelection()?.toString() ?? '') }
}

function copier(texte: string) {
  void navigator.clipboard.writeText(texte).catch((e) => notify.error(e, 'Copie impossible'))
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
  if (c.selection) liste.push({ label: 'Copier', kbd: 'Ctrl+C', sep: liste.length > 0, run: () => copier(c.selection) })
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
    const c = cibleDe(e.target)
    if (c.champ) return
    e.preventDefault()
    const items = entrees(c)
    if (items.length) ctxmenu.at = { ...position(e, e.target), items }
  }
  cible.addEventListener('contextmenu', ouvrirMenu)
  return () => cible.removeEventListener('contextmenu', ouvrirMenu)
}
