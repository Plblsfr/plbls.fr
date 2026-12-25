export interface PersonneProposee {
  cle: string
  nom: string
  pseudo?: string
  detail?: string
  groupe?: string
  mots?: string
}

export const sansAccents = (texte: string) => texte.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase().trim()

export function filtrerPersonnes<T extends PersonneProposee>(gens: T[], recherche: string): T[] {
  const q = sansAccents(recherche).replace(/^[@#]\s*/, '')
  if (!q) return gens
  const rang = (p: T) => {
    const champs = [p.nom.replace(/^#\s*/, ''), p.pseudo ?? '', p.mots ?? ''].map(sansAccents)
    if (champs.some((c) => c.startsWith(q))) return 0
    if (champs.some((c) => c.split(/[^\p{L}\p{N}]+/u).some((mot) => mot.startsWith(q)))) return 1
    return champs.some((c) => c.includes(q)) ? 2 : 3
  }
  const groupes = [...new Set(gens.map((p) => p.groupe))]
  return gens.map((p) => ({ p, r: rang(p) })).filter((x) => x.r < 3)
    .sort((a, b) => groupes.indexOf(a.p.groupe) - groupes.indexOf(b.p.groupe) || a.r - b.r).map((x) => x.p)
}
