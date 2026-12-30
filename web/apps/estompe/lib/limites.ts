export const UNITES = [
  { nom: 'Ko', octets: 1 << 10 },
  { nom: 'Mo', octets: 1 << 20 },
  { nom: 'Go', octets: 1 << 30 },
  { nom: 'To', octets: 2 ** 40 },
] as const
export type Unite = (typeof UNITES)[number]['nom']

/** Valeur à afficher dans le champ : la plus grande unité qui donne un nombre d'au plus deux décimales. */
export function decomposer(octets: number): { valeur: string; unite: Unite } {
  const u = [...UNITES].reverse().find((u) => octets >= u.octets && Number.isInteger((octets * 100) / u.octets)) ?? UNITES[0]
  return { valeur: String(Math.round((octets / u.octets) * 100) / 100).replace('.', ','), unite: u.nom }
}

/** Saisie rendue en octets (entier) ; `null` si ce n'est pas un nombre positif. */
export function enOctets(valeur: string, unite: Unite): number | null {
  const t = valeur.trim().replace(',', '.')
  if (!/^\d+(\.\d+)?$/.test(t)) return null
  const n = Math.round(Number(t) * (UNITES.find((u) => u.nom === unite) ?? UNITES[0]).octets)
  return n > 0 && Number.isSafeInteger(n) ? n : null
}
