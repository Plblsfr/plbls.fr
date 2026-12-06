import { ENTRACTE_URL, requestAt } from '../../lib/api'

export interface LienTelechargement { url: string; name: string; size: number; expires_in: number }

export const ANCIENNES_CLES = ['entracte.telechargements', 'entracte.telechargements.qualite']
export const ANCIEN_DOSSIER = 'entracte-hors-ligne'

export interface RacineOpfs { removeEntry(name: string, o?: { recursive?: boolean }): Promise<void> }

export function taille(octets: number | null | undefined): string {
  if (octets == null || !Number.isFinite(octets) || octets < 0) return ''
  const mo = octets / 1024 ** 2
  if (mo < 1000) return `${Math.max(1, Math.round(mo)).toLocaleString('fr-FR')} Mo`
  return `${(mo / 1024).toLocaleString('fr-FR', { maximumFractionDigits: 1 })} Go`
}

export function extension(nom: string): string {
  const i = nom.lastIndexOf('.')
  return i > 0 && i < nom.length - 1 ? nom.slice(i + 1).toUpperCase() : ''
}

export const absolue = (url: string, base = ENTRACTE_URL) => (/^https?:/.test(url) ? url : `${base}${url}`)

export const telechargementsApi = {
  lien: (id: string) => requestAt<LienTelechargement>(ENTRACTE_URL, 'POST', `/titles/${encodeURIComponent(id)}/download`),
}

export function ouvrirLien(url: string, nom: string) {
  const a = document.createElement('a')
  a.href = url
  a.download = nom
  a.rel = 'noopener'
  document.body.appendChild(a)
  a.click()
  a.remove()
}

export async function oublierHorsLigne(store: Pick<Storage, 'getItem' | 'removeItem'> | null, racine: () => Promise<RacineOpfs | null>) {
  if (!store || !ANCIENNES_CLES.some((c) => store.getItem(c) !== null)) return
  for (const c of ANCIENNES_CLES) store.removeItem(c)
  const r = await racine().catch(() => null)
  await r?.removeEntry(ANCIEN_DOSSIER, { recursive: true }).catch(() => {})
}

export async function racineNavigateur(): Promise<RacineOpfs | null> {
  try {
    const s = navigator.storage as { getDirectory?: () => Promise<unknown> } | undefined
    return s?.getDirectory ? ((await s.getDirectory()) as RacineOpfs) : null
  } catch { return null }
}
