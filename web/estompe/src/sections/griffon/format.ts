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

const enListe = (t: TypeBloc) => t === 'puce' || t === 'numero' || t === 'tache'
const retrait = (n: number) => '  '.repeat(n)
const chevrons = (texte: string) => texte.split('\n').map((l) => (l ? `> ${l}` : '>')).join('\n')

export function ecrireBloc(b: ContenuBloc): string {
  switch (b.type) {
    case 'paragraphe': return b.texte
    case 'titre': return `${'#'.repeat(b.niveau)} ${b.texte}`
    case 'puce': return `${retrait(b.niveau)}${b.marque} ${b.texte}`
    case 'numero': return `${retrait(b.niveau)}${b.numero}${b.delim} ${b.texte}`
    case 'tache': return `${retrait(b.niveau)}- [${b.fait ? 'x' : ' '}] ${b.texte}${b.echeance ? ` ${ECHEANCE} ${b.echeance}` : ''}`
    case 'citation': return chevrons(b.texte)
    case 'callout': return `> [!${b.genre}]${b.repli}${b.titre ? ` ${b.titre}` : ''}${b.texte ? `\n${chevrons(b.texte)}` : ''}`
    case 'code': return `${b.cloture}${b.langue}\n${b.texte ? `${b.texte}\n` : ''}${b.cloture}`
    case 'separateur': return b.marque
    case 'image': return `![${b.alt}](${b.src})`
    case 'inclusion': return `![[${b.cible}]]`
    case 'lien': return b.url
    case 'brut': return b.texte
  }
}

export function ecrire(blocs: ContenuBloc[]): string {
  let md = ''
  blocs.forEach((b, i) => {
    if (i > 0) md += enListe(blocs[i - 1].type) && enListe(b.type) ? '\n' : '\n\n'
    md += ecrireBloc(b)
  })
  return md
}

export const sansIds = (blocs: Bloc[]): ContenuBloc[] => blocs.map(({ id: _, ...b }) => b as ContenuBloc)

export function canonique(blocs: Bloc[]): Bloc[] {
  const sortie: Bloc[] = []
  for (const b of blocs) {
    const relus = lire(ecrireBloc(b))
    if (relus.length === 1 && relus[0].type === b.type) sortie.push({ ...relus[0], id: b.id })
    else if (relus.length === 0 && (b.type === 'paragraphe' || b.type === 'brut')) continue
    else sortie.push(...relus)
  }
  return sortie
}

export const blocVide = (type: TypeBloc = 'paragraphe', modele?: ContenuBloc): Bloc => {
  const n = modele && 'niveau' in modele && enListe(modele.type) ? modele.niveau : 0
  switch (type) {
    case 'titre': return avecId({ type, niveau: 2, texte: '' })
    case 'puce': return avecId({ type, niveau: n, marque: modele?.type === 'puce' ? modele.marque : '-', texte: '' })
    case 'numero': return avecId({ type, niveau: n, numero: modele?.type === 'numero' ? modele.numero + 1 : 1, delim: modele?.type === 'numero' ? modele.delim : '.', texte: '' })
    case 'tache': return avecId({ type, niveau: n, fait: false, echeance: '', texte: '' })
    case 'citation': return avecId({ type, texte: '' })
    case 'callout': return avecId({ type, genre: 'note', repli: '', titre: '', texte: '' })
    case 'code': return avecId({ type, cloture: '```', langue: '', texte: '' })
    case 'separateur': return avecId({ type, marque: '---' })
    case 'image': return avecId({ type, alt: '', src: '' })
    case 'inclusion': return avecId({ type, cible: '' })
    case 'lien': return avecId({ type, url: '' })
    case 'brut': return avecId({ type, texte: '' })
    default: return avecId({ type: 'paragraphe', texte: '' })
  }
}

export const aDuTexte = (b: ContenuBloc): b is Extract<ContenuBloc, { texte: string }> => 'texte' in b

export function raccourci(b: Bloc): Bloc | null {
  if (b.type !== 'paragraphe') return null
  const t = b.texte
  const garder = (x: ContenuBloc): Bloc => ({ ...x, id: b.id }) as Bloc
  let m = /^(#{1,6}) ([\s\S]*)$/.exec(t)
  if (m) return garder({ type: 'titre', niveau: m[1].length, texte: m[2] })
  m = /^(?:- )?\[( |x)?\] ([\s\S]*)$/.exec(t)
  if (m) return garder({ type: 'tache', niveau: 0, fait: m[1] === 'x', echeance: '', texte: m[2] })
  m = /^([-*+]) ([\s\S]*)$/.exec(t)
  if (m) return garder({ type: 'puce', niveau: 0, marque: m[1], texte: m[2] })
  m = /^(\d{1,9})([.)]) ([\s\S]*)$/.exec(t)
  if (m) return garder({ type: 'numero', niveau: 0, numero: Number(m[1]), delim: m[2], texte: m[3] })
  m = /^> ([\s\S]*)$/.exec(t)
  if (m) return garder({ type: 'citation', texte: m[1] })
  m = /^(`{3,}|~{3,})(\S*)$/.exec(t)
  if (m) return garder({ type: 'code', cloture: m[1], langue: m[2], texte: '' })
  if (/^(-{3,}|\*{3,}|_{3,})$/.test(t)) return garder({ type: 'separateur', marque: t })
  return null
}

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

export function titreDe(md: string): string {
  const b = lire(md).find((x) => aDuTexte(x) && x.type !== 'code' && x.type !== 'brut' && x.texte.trim())
  return b && aDuTexte(b) ? b.texte.split('\n')[0].replace(/[*_`~[\]#]/g, '').trim().slice(0, 300) : ''
}

export function apercu(md: string, n = 140): string {
  const texte = lire(md)
    .filter((b) => b.type !== 'titre' && b.type !== 'code' && b.type !== 'image' && b.type !== 'separateur')
    .map((b) => (aDuTexte(b) ? b.texte : b.type === 'lien' ? b.url : b.type === 'inclusion' ? b.cible : ''))
    .join(' ')
    .replace(/\[\[([^\]|]+)\|([^\]]+)\]\]/g, '$2')
    .replace(/\[\[([^\]]+)\]\]/g, '$1')
    .replace(/[*_`~>]/g, '')
    .replace(/\s+/g, ' ')
    .trim()
  return texte.length > n ? `${texte.slice(0, n - 1)}…` : texte
}
