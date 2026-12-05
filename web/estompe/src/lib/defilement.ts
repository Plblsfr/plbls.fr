export function suitLeBas(suivait: boolean, avant: number, apres: number, distanceAuBas: number): boolean {
  if (distanceAuBas < 2) return true
  if (apres < avant) return false
  return suivait || distanceAuBas < 80
}
