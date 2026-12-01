import type { Categorie, CleCategorie, Operation, Periode, PointHistorique, Question, Releve, Resume } from './api'
import { CLES, NOMS } from './calculs'

export const CATEGORIES: Categorie[] = CLES.map((key, position) => ({ key, name: NOMS[key], kind: key === 'revenus' ? 'revenus' : key === 'epargne' ? 'epargne' : 'depense', position }))

const MOIS = ['janvier', 'février', 'mars', 'avril', 'mai', 'juin', 'juillet', 'août', 'septembre', 'octobre', 'novembre', 'décembre']
const fin = (a: number, m: number) => new Date(Date.UTC(a, m, 0)).getUTCDate()

export function periode(annee: number, mois: number, p: Partial<Periode> = {}): Periode {
  const mm = String(mois).padStart(2, '0')
  return { id: `${annee}-${mm}-01`, start: `${annee}-${mm}-01`, end: `${annee}-${mm}-${fin(annee, mois)}`, label: `${MOIS[mois - 1]} ${annee}`, current: false, complete: true, ...p }
}

export function resume(p: Periode, lignes: [CleCategorie, number][], r: Partial<Resume> = {}): Resume {
  const aConfirmer = r.to_confirm?.amount ?? 0
  const total = lignes.reduce((n, [, m]) => n + m, 0) + aConfirmer
  return {
    period: p, known_through: p.current ? p.end : null, questions: 0, total, previous: null, average: null,
    categories: lignes.map(([key, amount]) => ({ key, name: NOMS[key], amount, share_bp: total > 0 ? Math.round((amount * 10_000) / total) : null, operations: 1 })),
    to_confirm: { key: 'a_confirmer', name: 'À confirmer', amount: 0, share_bp: 0, operations: 0 }, income: 0, savings: 0, ...r,
  }
}

export function operation(id: number, o: Partial<Operation> = {}): Operation {
  return {
    id, statement_id: 1, account_id: 1, date: '2026-11-18', value_date: '2026-11-18', purchase_date: '2026-11-18', counted_date: '2026-11-18', section: 'PAIEMENTS PAR CARTE', type: 'carte',
    label: 'CARTE 18/11 MARCHE COLLINE VILLENEUVE', details: [], merchant: 'MARCHE COLLINE VILLENEUVE', amount: 1240, direction: 'debit', merchant_id: 7, merchant_name: 'Marché Colline',
    merchant_ambiguous: false, category: 'courses', category_source: 'commercant', ...o,
  }
}

export function question(merchant: number | null, ids: number[], q: Partial<Question> = {}): Question {
  return {
    merchant_id: merchant, merchant_name: merchant === null ? null : `Commerçant ${merchant}`, reason: 'introuvable', suggestion: null, count: ids.length,
    operations: ids.map((id, i) => ({ id, date: `2026-11-${String(20 - i).padStart(2, '0')}`, amount: 1000 + id, direction: 'debit', type: 'carte', label: `CARTE ${id}` })), ...q,
  }
}

export function point(p: Periode, total: number, parts: Partial<Record<CleCategorie, number>> = {}): PointHistorique {
  return { ...p, total, categories: Object.entries(parts).map(([key, amount]) => ({ key: key as CleCategorie, amount: amount ?? 0 })), to_confirm: 0, income: 0, savings: 0 }
}

export function releve(id: number, r: Partial<Releve> = {}): Releve {
  return {
    id, account_id: 1, number: 11, year: 2026, from: '2026-10-31', to: '2026-11-26', old_balance: 100_000, new_balance: 90_000, total_debits: 50_000, total_credits: 40_000, operations: 41, pages: 3,
    sha256: 'a'.repeat(64), checks: { total_debits: { expected: 50_000, read: 50_000 }, total_credits: { expected: 40_000, read: 40_000 }, new_balance: { expected: 90_000, read: 90_000 }, operations: 41, unrecognized_lines: 0 },
    imported_at: '2026-11-27T08:00:00Z', ...r,
  }
}
