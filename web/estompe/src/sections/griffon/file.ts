export type Base = { title: string; content: string; folder_id: string | null }

export type Operation =
  | { op: 'creer-note'; id: string; folder_id: string | null; title: string; content: string }
  | { op: 'ecrire-note'; id: string; folder_id: string | null; title: string; content: string; version: number; base?: Base }
  | { op: 'supprimer-note'; id: string }
  | { op: 'restaurer-note'; id: string }
  | { op: 'creer-dossier'; id: string; parent_id: string | null; name: string }
  | { op: 'modifier-dossier'; id: string; name?: string; parent_id?: string | null }
  | { op: 'supprimer-dossier'; id: string }
  | { op: 'restaurer-dossier'; id: string }
  | { op: 'joindre'; id: string; local: string; nom: string; type: string }

const modifiable = (i: number, verrouille: boolean) => !(verrouille && i === 0)

function derniere(file: Operation[], id: string, verrouille: boolean): number {
  for (let i = file.length - 1; i >= 0; i--) {
    const o = file[i]
    if (o.op === 'joindre' || o.id !== id) continue
    return modifiable(i, verrouille) ? i : -1
  }
  return -1
}

export function ajouter(file: Operation[], op: Operation, verrouille = false): Operation[] {
  const suite = [...file]
  if (op.op === 'ecrire-note') {
    const i = derniere(suite, op.id, verrouille)
    const p = i >= 0 ? suite[i] : null
    if (p?.op === 'creer-note' || p?.op === 'ecrire-note') {
      suite[i] = { ...p, folder_id: op.folder_id, title: op.title, content: op.content }
      return suite
    }
  }
  if (op.op === 'modifier-dossier') {
    const i = derniere(suite, op.id, verrouille)
    const p = i >= 0 ? suite[i] : null
    if (p?.op === 'creer-dossier') {
      suite[i] = { ...p, ...(op.name !== undefined ? { name: op.name } : {}), ...(op.parent_id !== undefined ? { parent_id: op.parent_id } : {}) }
      return suite
    }
    if (p?.op === 'modifier-dossier') {
      suite[i] = { ...p, ...op }
      return suite
    }
  }
  if (op.op === 'supprimer-note') {
    const creation = suite.findIndex((o, i) => o.op === 'creer-note' && o.id === op.id && modifiable(i, verrouille))
    if (creation >= 0) return suite.filter((o, i) => i < creation || o.op === 'joindre' || o.id !== op.id)
  }
  suite.push(op)
  return suite
}

export function apresEcriture(file: Operation[], id: string, version: number, base?: Base): Operation[] {
  return file.map((o) => (o.op === 'ecrire-note' && o.id === id ? { ...o, version, ...(base ? { base } : {}) } : o))
}

export function reorienter(file: Operation[], de: string, vers: string, version: number): Operation[] {
  return file.map((o) => (o.op === 'ecrire-note' && o.id === de ? { ...o, id: vers, version } : o))
}

export const enAttente = (file: Operation[], id: string) => file.some((o) => o.op !== 'joindre' && o.id === id && (o.op === 'creer-note' || o.op === 'ecrire-note' || o.op === 'creer-dossier' || o.op === 'modifier-dossier'))

export const creationEnAttente = (file: Operation[], id: string) => file.some((o) => (o.op === 'creer-note' || o.op === 'creer-dossier') && o.id === id)

type Modifs = { lignes: Map<number, string | null>; ajouts: Map<number, string[]> }

function modifications(base: string[], autre: string[]): Modifs {
  let debut = 0
  while (debut < base.length && debut < autre.length && base[debut] === autre[debut]) debut++
  let fin = 0
  while (fin < base.length - debut && fin < autre.length - debut && base[base.length - 1 - fin] === autre[autre.length - 1 - fin]) fin++
  const a = base.slice(debut, base.length - fin)
  const b = autre.slice(debut, autre.length - fin)
  const m: Modifs = { lignes: new Map(), ajouts: new Map() }
  const grand = a.length * b.length > 4_000_000
  const l = Array.from({ length: grand ? 0 : a.length + 1 }, () => new Uint32Array(b.length + 1))
  if (!grand) {
    for (let i = a.length - 1; i >= 0; i--) for (let j = b.length - 1; j >= 0; j--) l[i][j] = a[i] === b[j] ? l[i + 1][j + 1] + 1 : Math.max(l[i + 1][j], l[i][j + 1])
  }
  let i = 0
  let j = 0
  while (i < a.length || j < b.length) {
    const i0 = i
    const j0 = j
    while ((i < a.length || j < b.length) && !(i < a.length && j < b.length && a[i] === b[j])) {
      if (grand) { i = a.length; j = b.length }
      else if (j >= b.length || (i < a.length && l[i + 1][j] >= l[i][j + 1])) i++
      else j++
    }
    for (let k = 0; k < i - i0; k++) m.lignes.set(debut + i0 + k, k < j - j0 ? b[j0 + k] : null)
    if (j - j0 > i - i0) m.ajouts.set(debut + i, b.slice(j0 + i - i0, j))
    i++
    j++
  }
  return m
}

function fusionnerTexte(base: string, mien: string, leur: string): string | null {
  if (mien === base || mien === leur) return leur
  if (leur === base) return mien
  const b = base.split('\n')
  const a = modifications(b, mien.split('\n'))
  const z = modifications(b, leur.split('\n'))
  const sortie: string[] = []
  for (let i = 0; i <= b.length; i++) {
    const deux = z.ajouts.get(i) ?? []
    const miens = a.ajouts.get(i) ?? []
    sortie.push(...deux)
    if (miens.join('\n') !== deux.join('\n')) sortie.push(...miens)
    if (i === b.length) break
    const x = a.lignes.get(i)
    const y = z.lignes.get(i)
    if (x !== undefined && y !== undefined && x !== y) return null
    const ligne = x !== undefined ? x : y !== undefined ? y : b[i]
    if (ligne !== null) sortie.push(ligne)
  }
  return sortie.join('\n')
}

export function fusionner(base: Base, mien: Base, leur: Base): Base | null {
  const choix = <T>(b: T, m: T, l: T): { v: T } | null => (m === b || m === l ? { v: l } : l === b ? { v: m } : null)
  const title = choix(base.title, mien.title, leur.title)
  const folder = choix(base.folder_id, mien.folder_id, leur.folder_id)
  const content = fusionnerTexte(base.content, mien.content, leur.content)
  return title && folder && content !== null ? { title: title.v, folder_id: folder.v, content } : null
}
