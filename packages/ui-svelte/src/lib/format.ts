const UNITES = ['o', 'Ko', 'Mo', 'Go', 'To']

export function octets(n: number | null | undefined, base: 1024 | 1000 = 1024): string {
  if (n == null || !Number.isFinite(n) || n < 0) return ''
  let v = n
  let u = 0
  while (v >= base && u < UNITES.length - 1) { v /= base; u++ }
  return `${v.toLocaleString('fr-FR', { maximumFractionDigits: u === 0 || v >= 100 ? 0 : 1 })} ${UNITES[u]}`
}

export function duree(secondes: number): string {
  const s = Math.max(0, Math.floor(secondes))
  if (s < 60) return `${s} s`
  const m = Math.floor(s / 60)
  if (m < 60) return `${m}:${String(s % 60).padStart(2, '0')}`
  return `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, '0')}`
}

export function pluriel(n: number, singulier: string, pluriel = `${singulier}s`): string {
  return `${n.toLocaleString('fr-FR')} ${Math.abs(n) >= 2 ? pluriel : singulier}`
}
