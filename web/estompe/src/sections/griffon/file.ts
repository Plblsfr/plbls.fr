export type Operation =
  | { op: 'creer-note'; id: string; folder_id: string | null; title: string; content: string }
  | { op: 'ecrire-note'; id: string; folder_id: string | null; title: string; content: string; version: number }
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

export function apresEcriture(file: Operation[], id: string, version: number): Operation[] {
  return file.map((o) => (o.op === 'ecrire-note' && o.id === id ? { ...o, version } : o))
}

export function reorienter(file: Operation[], de: string, vers: string, version: number): Operation[] {
  return file.map((o) => (o.op === 'ecrire-note' && o.id === de ? { ...o, id: vers, version } : o))
}

export const enAttente = (file: Operation[], id: string) => file.some((o) => o.op !== 'joindre' && o.id === id && (o.op === 'creer-note' || o.op === 'ecrire-note' || o.op === 'creer-dossier' || o.op === 'modifier-dossier'))

export const creationEnAttente = (file: Operation[], id: string) => file.some((o) => (o.op === 'creer-note' || o.op === 'creer-dossier') && o.id === id)
