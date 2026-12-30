export function cranSuivant(hauteurs: number[], depart: number, hauteur: number): number {
  const proche = hauteurs.reduce((m, h, i) => (Math.abs(h - hauteur) < Math.abs(hauteurs[m] - hauteur) ? i : m), 0)
  const ecart = hauteur - hauteurs[depart]
  if (proche !== depart || Math.abs(ecart) <= 40) return proche
  return Math.max(0, Math.min(hauteurs.length - 1, depart + Math.sign(ecart)))
}
