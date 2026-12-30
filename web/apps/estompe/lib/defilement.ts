export function suitLeBas(suivait: boolean, avant: number, apres: number, distanceAuBas: number, parGeste = true): boolean {
  if (distanceAuBas < 2) return true
  if (apres < avant) return suivait && !parGeste
  return suivait || distanceAuBas < 80
}

export const sousLeBas = (distanceAuBas: number) => distanceAuBas >= 1
