/** Recherche de messages : aide à la saisie des filtres, surlignage et dernières recherches (par appareil). */

export type Scope = 'all' | 'server' | 'conv'
export interface SearchContext { pseudos: string[]; channels: string[]; servers: string[] }
export interface Suggestion { label: string; insert: string }

const FILTERS = ['de', 'dans', 'serveur', 'mentionne', 'avant', 'après', 'pendant', 'a', 'épinglé']
const HAS = ['fichier', 'image', 'vidéo', 'lien', 'sondage']

const ACCENTS = /[àâäéèêëîïôöùûüç]/g
const PLAIN: Record<string, string> = { à: 'a', â: 'a', ä: 'a', é: 'e', è: 'e', ê: 'e', ë: 'e', î: 'i', ï: 'i', ô: 'o', ö: 'o', ù: 'u', û: 'u', ü: 'u', ç: 'c' }
/** Minuscules sans accents, de même longueur que le texte (les positions restent valables). */
export const fold = (s: string) => s.toLowerCase().replace(ACCENTS, (c) => PLAIN[c])

export const quote = (v: string) => (/\s/.test(v) ? `"${v}"` : v)

export function suggestions(input: string, ctx: SearchContext): Suggestion[] {
  const tok = input.split(/\s+/).at(-1) ?? ''
  const cut = tok.indexOf(':')
  if (cut < 0 || tok.startsWith('"') || tok.startsWith('-')) return []
  const head = input.slice(0, input.length - tok.length)
  const key = fold(tok.slice(0, cut))
  const val = fold(tok.slice(cut + 1).replace(/^["#@]/, ''))
  const pool: Record<string, string[]> = { de: ctx.pseudos, mentionne: ctx.pseudos, dans: ctx.channels, serveur: ctx.servers, a: HAS, epingle: ['oui'] }
  const prefix = tok.slice(0, cut + 1)
  return (pool[key] ?? [])
    .filter((v) => fold(v).startsWith(val) && fold(v) !== val)
    .slice(0, 8)
    .map((v) => ({ label: v, insert: `${head}${prefix}${key === 'dans' ? '#' : ''}${quote(v)} ` }))
}

/** Mots à surligner : le texte libre sans les filtres, les exclusions ni les guillemets. */
export function highlightTerms(input: string): string[] {
  const terms: string[] = []
  for (const t of input.match(/"[^"]*"|\S+/g) ?? []) {
    if (t.startsWith('-') || /^[^\s"]+:\S/.test(t) && FILTERS.some((k) => fold(k) === fold(t.slice(0, t.indexOf(':'))))) continue
    terms.push(...t.replace(/"/g, '').split(/\s+/))
  }
  // Racines : « réunions » surligne aussi « réunion ».
  return terms.map((t) => fold(t).replace(/[^\p{L}\p{N}]/gu, '')).filter((t) => t.length >= 2).map((t) => (t.length > 3 ? t.replace(/[sx]$/, '') : t))
}

export interface Piece { text: string; hit: boolean }

/** Extrait d'environ `width` caractères autour du premier terme trouvé, termes marqués. */
export function excerpt(content: string, terms: string[], width = 180): Piece[] {
  const plain = fold(content)
  const hits: [number, number][] = []
  for (const t of terms) for (let i = plain.indexOf(t); i >= 0; i = plain.indexOf(t, i + t.length)) hits.push([i, i + t.length])
  hits.sort((a, b) => a[0] - b[0])
  const merged: [number, number][] = []
  for (const h of hits) {
    const last = merged.at(-1)
    if (last && h[0] <= last[1]) last[1] = Math.max(last[1], h[1])
    else merged.push([...h])
  }
  const from = Math.max(0, (merged[0]?.[0] ?? 0) - Math.floor(width / 4))
  const to = Math.min(content.length, from + width)
  const out: Piece[] = []
  let at = from
  for (const [a, b] of merged) {
    if (b <= from || a >= to) continue
    if (a > at) out.push({ text: content.slice(at, a), hit: false })
    out.push({ text: content.slice(Math.max(a, at), Math.min(b, to)), hit: true })
    at = Math.min(b, to)
  }
  if (at < to) out.push({ text: content.slice(at, to), hit: false })
  if (from > 0) out.unshift({ text: '…', hit: false })
  if (to < content.length) out.push({ text: '…', hit: false })
  return out
}

const mots = (s: string) => fold(s).split(/[^\p{L}\p{N}]+/u).filter(Boolean)

export function rang(saisie: string, label: string, proches = ''): number {
  const q = mots(saisie)
  if (!q.length) return -1
  const texte = fold(label)
  const debuts = mots(`${label} ${proches}`)
  if (!q.every((m) => texte.includes(m) || debuts.some((d) => d.startsWith(m)))) return -1
  const titre = mots(label)
  return titre[0]?.startsWith(q[0]) ? 0 : titre.some((d) => d.startsWith(q[0])) ? 1 : texte.includes(q[0]) ? 2 : 3
}

type Lire<T> = (e: T) => [label: string, proches?: string]
const parRang = <T>(liste: readonly T[], saisie: string, lire: Lire<T>) => liste.map((e) => { const r = rang(saisie, ...lire(e)); return { e, r: r < 0 ? 9 : r } }).sort((a, b) => a.r - b.r)
export const trier = <T>(liste: readonly T[], saisie: string, lire: Lire<T>): T[] => parRang(liste, saisie, lire).map((x) => x.e)
export const classer = <T>(liste: readonly T[], saisie: string, lire: Lire<T>): T[] => parRang(liste, saisie, lire).filter((x) => x.r < 9).map((x) => x.e)

const palier = (saisie: string, labels: readonly string[]) => Math.min(...labels.map((l) => { const r = rang(saisie, l); return r < 0 ? 2 : r < 2 ? 0 : 1 }))
export const parForce = <T>(groupes: readonly T[], saisie: string, labels: (g: T) => string[]): T[] => groupes.map((g) => ({ g, p: palier(saisie, labels(g)) })).sort((a, b) => a.p - b.p).map((x) => x.g)

const KEY = 'estompe:recherches'
const MAX_RECENT = 10

export function recentSearches(): string[] {
  try {
    const l = JSON.parse(localStorage.getItem(KEY) ?? '[]')
    return Array.isArray(l) ? l.filter((s) => typeof s === 'string') : []
  } catch { return [] }
}

export function rememberSearch(q: string): string[] {
  const l = [q, ...recentSearches().filter((s) => s !== q)].slice(0, MAX_RECENT)
  try { localStorage.setItem(KEY, JSON.stringify(l)) } catch { /* stockage indisponible : ignoré */ }
  return l
}

export function clearRecentSearches() {
  try { localStorage.removeItem(KEY) } catch { /* ignoré */ }
}
