export function graduations(valeurs: (number | null)[], pasMin = 1): number[] {
  const lues = valeurs.filter((v) => v !== null)
  const min = lues.reduce((a, b) => Math.min(a, b), lues[0] ?? 0)
  const max = lues.reduce((a, b) => Math.max(a, b), lues[0] ?? 0)
  const brut = Math.max(pasMin, (max - min) / 4)
  const ordre = 10 ** Math.floor(Math.log10(brut) + 1e-9)
  const pas = [1, 2, 5, 10].map((m) => m * ordre).find((p) => p >= brut * (1 - 1e-9)) ?? brut
  const premier = Math.floor(min / pas)
  const dernier = Math.max(premier + 1, Math.ceil(max / pas))
  return Array.from({ length: dernier - premier + 1 }, (_, i) => (premier + i) * pas)
}

export function plusProche(instants: number[], vise: number): number {
  let choisi = 0
  instants.forEach((t, i) => { if (Math.abs(t - vise) < Math.abs(instants[choisi] - vise)) choisi = i })
  return choisi
}

export function trace(instants: number[], valeurs: (number | null)[], ecart: number, x: (t: number) => number, y: (v: number) => number): string {
  let d = ''
  let precedent: number | null = null
  instants.forEach((t, i) => {
    const v = valeurs[i]
    if (v == null) { precedent = null; return }
    const point = `${x(t).toFixed(1)} ${y(v).toFixed(1)}`
    d += precedent !== null && t - precedent <= ecart ? `L${point}` : `M${point}h0`
    precedent = t
  })
  return d
}
