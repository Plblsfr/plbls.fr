import { type CodeRefus, type Controle, type LimitesEnvoi, type Refus, type ResultatImport } from './api'

const MARGE_ENVOI = 1024 * 1024

export type Issue = ResultatImport | { file: string; status: 'failed'; message: string }

export interface Lots { lots: File[][]; tropGros: File[] }

export function lots(fichiers: File[], max: LimitesEnvoi): Lots {
  const tropGros: File[] = []
  const res: File[][] = []
  let courant: File[] = []
  let taille = 0
  for (const f of fichiers) {
    if (f.size > max.file_bytes) { tropGros.push(f); continue }
    if (courant.length && (courant.length >= max.files || taille + f.size > max.upload_bytes - MARGE_ENVOI)) { res.push(courant); courant = []; taille = 0 }
    courant.push(f)
    taille += f.size
  }
  if (courant.length) res.push(courant)
  return { lots: res, tropGros }
}

export interface Bilan { importes: number; deja: number; refuses: number; operations: number }

export function bilan(issues: Issue[]): Bilan {
  const b: Bilan = { importes: 0, deja: 0, refuses: 0, operations: 0 }
  for (const i of issues) {
    if (i.status === 'imported') { b.importes += 1; b.operations += i.statement.operations }
    else if (i.status === 'already_imported') b.deja += 1
    else b.refuses += 1
  }
  return b
}

const RANG: Record<Issue['status'], number> = { rejected: 0, failed: 0, imported: 1, already_imported: 2 }
export const parGravite = (issues: Issue[]) => issues.toSorted((a, b) => RANG[a.status] - RANG[b.status])

export function raisonControle(r: Refus): string {
  const raisons: string[] = []
  if (r.gaps?.length) raisons.push('les totaux lus ne correspondent pas aux totaux imprimés sur le relevé')
  if (r.unrecognized_lines?.length) raisons.push(r.unrecognized_lines.length > 1 ? 'des lignes du relevé n’ont pas été reconnues' : 'une ligne du relevé n’a pas été reconnue')
  if (r.missing?.length) raisons.push('des éléments du relevé sont introuvables')
  if (!raisons.length) return 'le relevé ne passe pas les vérifications.'
  return `${raisons.length > 1 ? `${raisons.slice(0, -1).join(', ')} et ${raisons.at(-1)}` : raisons[0]}.`
}

const REFUS: Record<CodeRefus, string> = {
  not_a_pdf: 'Ce fichier n’est pas un PDF.',
  unreadable_pdf: 'Ce PDF est illisible.',
  too_large: 'Ce fichier dépasse 8 Mo.',
  unknown_format: 'Ce n’est pas un relevé de compte du Crédit Mutuel de Bretagne.',
  conflict: 'Ce relevé est déjà en cours d’import. Réessaie dans un instant.',
  checks_failed: 'Les totaux lus ne correspondent pas aux totaux imprimés sur le relevé.',
}

export const messageRefus = (r: Refus) => REFUS[r.code as CodeRefus] ?? r.message

export const CONTROLES: Record<Controle, string> = { total_debits: 'Débits', total_credits: 'Crédits', new_balance: 'Solde final' }
