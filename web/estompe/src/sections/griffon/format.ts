export type GenreCallout = 'note' | 'info' | 'astuce' | 'important' | 'attention' | 'danger' | (string & {})

export type ContenuBloc =
  | { type: 'paragraphe'; texte: string }
  | { type: 'titre'; niveau: number; texte: string }
  | { type: 'puce'; niveau: number; marque: string; texte: string }
  | { type: 'numero'; niveau: number; numero: number; delim: string; texte: string }
  | { type: 'tache'; niveau: number; fait: boolean; echeance: string; texte: string }
  | { type: 'citation'; texte: string }
  | { type: 'callout'; genre: GenreCallout; repli: '' | '+' | '-'; titre: string; texte: string }
  | { type: 'code'; cloture: string; langue: string; texte: string }
  | { type: 'separateur'; marque: string }
  | { type: 'image'; alt: string; src: string }
  | { type: 'inclusion'; cible: string }
  | { type: 'lien'; url: string }
  | { type: 'brut'; texte: string }

export type TypeBloc = ContenuBloc['type']
export type Bloc = ContenuBloc & { id: string }

export const CALLOUTS: { genre: GenreCallout; label: string }[] = [
  { genre: 'note', label: 'Note' },
  { genre: 'info', label: 'Info' },
  { genre: 'astuce', label: 'Astuce' },
  { genre: 'important', label: 'Important' },
  { genre: 'attention', label: 'Attention' },
  { genre: 'danger', label: 'Danger' },
]

export const ECHEANCE = '📅'

export function nouvelId(): string {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') return crypto.randomUUID()
  const o = new Uint8Array(16)
  crypto.getRandomValues(o)
  o[6] = (o[6] & 0x0f) | 0x40
  o[8] = (o[8] & 0x3f) | 0x80
  const h = [...o].map((b) => b.toString(16).padStart(2, '0')).join('')
  return `${h.slice(0, 8)}-${h.slice(8, 12)}-${h.slice(12, 16)}-${h.slice(16, 20)}-${h.slice(20)}`
}

const avecId = (b: ContenuBloc): Bloc => ({ ...b, id: nouvelId() }) as Bloc

const RE = {
  cloture: /^(`{3,}|~{3,})(.*)$/,
  titre: /^(#{1,6}) (.*)$/,
  separateur: /^(-{3,}|\*{3,}|_{3,})\s*$/,
  tache: /^( *)[-*+] \[([ xX])\] (.*)$/,
  puce: /^( *)([-*+]) (.*)$/,
  numero: /^( *)(\d{1,9})([.)]) (.*)$/,
  callout: /^> ?\[!([A-Za-z][\w-]*)\]([+-]?) ?(.*)$/,
  citation: /^>/,
  image: /^!\[([^\]\n]*)\]\(([^)\s]+)\)$/,
  inclusion: /^!\[\[([^\]\n]+)\]\]$/,
  lien: /^https?:\/\/\S+$/,
  brut: /^\s*(\||<)/,
  echeance: new RegExp(`^(.*?) ${ECHEANCE} (\\d{4}-\\d{2}-\\d{2})$`),
}

const debutDeBloc = (l: string) =>
  RE.cloture.test(l.trimStart()) || RE.titre.test(l) || RE.puce.test(l) || RE.numero.test(l) || RE.citation.test(l) || RE.separateur.test(l)

const niveau = (indentation: string) => Math.min(Math.floor(indentation.length / 2), 8)

const sansChevron = (l: string) => l.replace(/^> ?/, '')

export function lire(md: string): Bloc[] {
  const lignes = md.replace(/\r\n?/g, '\n').split('\n')
  const blocs: Bloc[] = []
  let i = 0
  while (i < lignes.length) {
    const l = lignes[i]
    if (!l.trim()) { i++; continue }
    const f = RE.cloture.exec(l.trimStart())
    if (f) {
      const cloture = f[1]
      const interieur: string[] = []
      i++
      while (i < lignes.length) {
        const c = lignes[i].trim()
        if (c.startsWith(cloture[0].repeat(cloture.length)) && /^(`+|~+)$/.test(c) && c[0] === cloture[0]) { i++; break }
        interieur.push(lignes[i])
        i++
      }
      blocs.push(avecId({ type: 'code', cloture, langue: f[2].trim(), texte: interieur.join('\n') }))
      continue
    }
    let m = RE.titre.exec(l)
    if (m) { blocs.push(avecId({ type: 'titre', niveau: m[1].length, texte: m[2].trim() })); i++; continue }
    if (RE.separateur.test(l)) { blocs.push(avecId({ type: 'separateur', marque: l.trim() })); i++; continue }
    m = RE.tache.exec(l)
    if (m) {
      const e = RE.echeance.exec(m[3])
      blocs.push(avecId({ type: 'tache', niveau: niveau(m[1]), fait: m[2] !== ' ', echeance: e ? e[2] : '', texte: e ? e[1] : m[3] }))
      i++
      continue
    }
    m = RE.puce.exec(l)
    if (m) { blocs.push(avecId({ type: 'puce', niveau: niveau(m[1]), marque: m[2], texte: m[3] })); i++; continue }
    m = RE.numero.exec(l)
    if (m) { blocs.push(avecId({ type: 'numero', niveau: niveau(m[1]), numero: Number(m[2]), delim: m[3], texte: m[4] })); i++; continue }
    if (RE.citation.test(l)) {
      const corps: string[] = []
      const c = RE.callout.exec(l)
      if (c) i++
      while (i < lignes.length && RE.citation.test(lignes[i])) {
        if (corps.length && RE.callout.test(lignes[i])) break
        corps.push(sansChevron(lignes[i]))
        i++
      }
      if (c) blocs.push(avecId({ type: 'callout', genre: c[1].toLowerCase(), repli: c[2] as '' | '+' | '-', titre: c[3].trim(), texte: corps.join('\n') }))
      else blocs.push(avecId({ type: 'citation', texte: corps.join('\n') }))
      continue
    }
    m = RE.image.exec(l.trim())
    if (m) { blocs.push(avecId({ type: 'image', alt: m[1], src: m[2] })); i++; continue }
    m = RE.inclusion.exec(l.trim())
    if (m) { blocs.push(avecId({ type: 'inclusion', cible: m[1].trim() })); i++; continue }
    if (RE.lien.test(l.trim())) { blocs.push(avecId({ type: 'lien', url: l.trim() })); i++; continue }
    if (RE.brut.test(l)) {
      const corps: string[] = []
      while (i < lignes.length && lignes[i].trim()) { corps.push(lignes[i]); i++ }
      blocs.push(avecId({ type: 'brut', texte: corps.join('\n') }))
      continue
    }
    const corps = [l]
    i++
    while (i < lignes.length && lignes[i].trim() && !debutDeBloc(lignes[i])) { corps.push(lignes[i]); i++ }
    blocs.push(avecId({ type: 'paragraphe', texte: corps.map((x) => x.replace(/\s+$/, '')).join('\n') }))
  }
  return blocs
}

export const aDuTexte = (b: ContenuBloc): b is Extract<ContenuBloc, { texte: string }> => 'texte' in b

function horsCode(md: string): string {
  const sortie: string[] = []
  let cloture: string | null = null
  for (const ligne of md.split('\n')) {
    const r = ligne.trimStart()
    const m = /^(`{3,}|~{3,})/.exec(r)
    const marque = m && [...m[1]].every((c) => c === m[1][0]) ? m[1] : ''
    if (cloture) {
      if (marque?.startsWith(cloture) && !r.slice(marque.length).trim()) cloture = null
      sortie.push('')
    } else if (marque) {
      cloture = marque
      sortie.push('')
    } else sortie.push(ligne.replace(/(`+)[\s\S]*?\1/g, ' '))
  }
  return sortie.join('\n')
}

const carDeTag = /[\p{L}\p{N}_\-/]/u

export function tags(md: string): string[] {
  const t = [...horsCode(md)]
  const vus = new Set<string>()
  for (let i = 0; i < t.length; i++) {
    if (t[i] !== '#') continue
    const avant = i === 0 ? ' ' : t[i - 1]
    if (!(/\s/.test(avant) || '(,;'.includes(avant))) continue
    let mot = ''
    for (let j = i + 1; j < t.length && carDeTag.test(t[j]); j++) mot += t[j]
    mot = mot.replace(/[/-]+$/, '').toLowerCase()
    if (!mot || !/\p{L}/u.test(mot) || [...mot].length > 64) continue
    vus.add(mot)
  }
  return [...vus].sort()
}

export function cible(lien: string): string | null {
  const t = lien.split(/[|#]/)[0].trim()
  return t && [...t].length <= 300 ? t.toLowerCase() : null
}

export function liens(md: string): string[] {
  const vus = new Set<string>()
  for (const ligne of horsCode(md).split('\n')) {
    let reste = ligne
    for (;;) {
      const d = reste.indexOf('[[')
      if (d < 0) break
      const apres = reste.slice(d + 2)
      const f = apres.indexOf(']]')
      if (f < 0) break
      const interieur = apres.slice(0, f)
      const k = interieur.lastIndexOf('[[')
      if (k >= 0) { reste = apres.slice(k); continue }
      const c = cible(interieur)
      if (c) vus.add(c)
      reste = apres.slice(f + 2)
    }
  }
  return [...vus].sort()
}

export const FICHIER = 'griffon:file/'
export const LOCAL = 'griffon:local/'

export function epurer(texte: string): string {
  return texte
    .replace(/^[ \t]*```mermaid[\s\S]*?^[ \t]*```[ \t]*$/gm, 'Schéma')
    .replace(/^[ \t]*\|?[ \t]*:?-{3,}[-:| \t]*$/gm, '')
    .replace(/!?\[\[([^\]|]+)\|([^\]]+)\]\]/g, '$2')
    .replace(/!?\[\[([^\]]+)\]\]/g, '$1')
    .replace(/!?\[([^\]]*)\]\([^)\s]*\)/g, '$1')
    .replace(/(^|\s)\[\^[^\]\s^]+\]:?/g, '$1')
    .replace(/\[\^[^\]\s^]+\]/g, '')
    .replace(/(^|[ \t]|… )(?:[-*+] )?\[[ xX]\] /gm, '$1')
    .replace(/^[ \t]*(?:#{1,6}|[-*+]|\d{1,9}[.)])[ \t]+/gm, '')
    .replace(/^[ \t]*(?:`{3,}|~{3,}).*$/gm, '')
    .replace(/^>[ \t]?(?:\[![\w-]+\][+-]?[ \t]?)?/gm, '')
    .replace(/^[ \t]*\|[ \t]*|[ \t]*\|[ \t]*$/gm, '')
    .replace(/[ \t]*\|[ \t]*/g, ' · ')
    .replace(/==|\*+|__|~~|`/g, '')
}

export function apercu(md: string, n = 140): string {
  const blocs = lire(md)
  const texte = epurer(blocs
    .filter((b) => b.type !== 'titre' && b.type !== 'code' && b.type !== 'image' && b.type !== 'separateur')
    .map((b) => (aDuTexte(b) ? b.texte : b.type === 'lien' ? b.url : b.type === 'inclusion' ? b.cible : ''))
    .join('\n'))
    .replace(/[_>]/g, '')
    .replace(/\s+/g, ' ')
    .trim() || resume(blocs)
  return texte.length > n ? `${texte.slice(0, n - 1)}…` : texte
}

function resume(blocs: Bloc[]): string {
  const titre = blocs.find((b) => b.type === 'titre')
  if (titre?.type === 'titre') return epurer(titre.texte)
  if (blocs.some((b) => b.type === 'code' && b.langue === 'mermaid')) return 'Schéma'
  const image = blocs.find((b) => b.type === 'image')
  if (image?.type === 'image') return /\.pdf$/i.test(image.alt) ? 'Fichier PDF' : 'Photo'
  return blocs.some((b) => b.type === 'code') ? 'Code' : ''
}
