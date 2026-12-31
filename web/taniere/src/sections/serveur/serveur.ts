export interface Reglages { frequency: string; threshold: number; always: boolean; volumes: boolean; networks: boolean }
export interface Passage { id: string; status: string; message: string | null; started_at: string }
export interface Serveur { uuid: string; name: string; reachable: boolean; cleanup: Reglages; runs: Passage[]; proxy: { type: string | null; status: string | null } }

export const FREQUENCES: [string, string][] = [['hourly', 'Toutes les heures'], ['daily', 'Chaque jour'], ['weekly', 'Chaque semaine'], ['monthly', 'Chaque mois']]
const CRONS: Record<string, string> = { '0 * * * *': 'hourly', '0 0 * * *': 'daily', '0 0 * * 0': 'weekly', '0 0 1 * *': 'monthly' }
export const frequenceDe = (f: string) => CRONS[f] ?? f

export function bilanDe(p: Passage): string {
  if (p.status === 'running') return 'En cours'
  if (p.status !== 'success') return `Raté : ${p.message ?? 'raison inconnue'}`
  const [avant, apres] = [...(p.message ?? '').matchAll(/(\d+)\s*%/g)].map((m) => m[1])
  return avant && apres ? `Disque rempli à ${avant} % avant, ${apres} % après` : 'Terminé'
}
