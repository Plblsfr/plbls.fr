import type { VoyageResume } from './api'

const JOUR = 86_400_000

export const fin = (v: VoyageResume) => {
  if (v.resume?.fin_at) return Date.parse(v.resume.fin_at)
  return v.depart_at ? Date.parse(v.depart_at) + Math.max(0, (v.resume?.jours ?? 1) - 1) * JOUR : null
}

export const passe = (v: VoyageResume) => { const f = fin(v); return f !== null && f < Date.now() - JOUR }

export function ordonner(voyages: VoyageResume[], filtre: 'avenir' | 'passes'): VoyageResume[] {
  const t = (v: VoyageResume) => (v.depart_at ? Date.parse(v.depart_at) : Infinity)
  return [...voyages].sort((a, b) => (filtre === 'avenir' ? t(a) - t(b) : t(b) - t(a)) || 0)
}
