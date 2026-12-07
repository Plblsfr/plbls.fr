export type Saison = 'noel'

const CLE = 'plbls-saison'

export function saisonDu(d: Date): Saison | null {
  const m = d.getMonth()
  return m === 11 || (m === 0 && d.getDate() <= 6) ? 'noel' : null
}

export function surtitreDu(d: Date, saison: Saison | null): string {
  if (!saison) return 'plbls.fr · connexion'
  const j = d.getDate()
  if (d.getMonth() === 0) return `Bonne année · ${d.getFullYear()}`
  if (j < 24) return `J-${25 - j} · nuit de Noël`
  if (j === 24) return 'Veillée de Noël'
  if (j === 25) return 'Joyeux Noël'
  return "Nuit d'hiver"
}

export function decorEteint(): boolean {
  try { return localStorage.getItem(CLE) === 'off' } catch { return false }
}

export function memoriserDecor(allume: boolean): void {
  try {
    if (allume) localStorage.removeItem(CLE)
    else localStorage.setItem(CLE, 'off')
  } catch { return }
}
