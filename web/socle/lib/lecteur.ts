/** Sans geste pendant ce temps, une lecture en cours masque ses commandes. */
export const IDLE_MS = 2500
export const CHARGEMENT_MS = 10_000

export type Shortcut = 'toggle' | 'back' | 'forward' | 'louder' | 'quieter' | 'mute' | 'fullscreen' | 'skip'
export const SEEK_STEP = 10
export const VOLUME_STEP = 5
const SHORTCUTS: Record<string, Shortcut> = {
  ' ': 'toggle', k: 'toggle', ArrowLeft: 'back', j: 'back', ArrowRight: 'forward', l: 'forward', ArrowUp: 'louder', ArrowDown: 'quieter', m: 'mute', f: 'fullscreen', s: 'skip',
}

export function shortcut(e: Pick<KeyboardEvent, 'key' | 'ctrlKey' | 'metaKey' | 'altKey'>): Shortcut | null {
  if (e.ctrlKey || e.metaKey || e.altKey) return null
  return SHORTCUTS[e.key.length === 1 ? e.key.toLowerCase() : e.key] ?? null
}

export type Range = [number, number]

const PISTE_LUE = 'var(--rose-fonce)'
const PISTE_CHARGEE = 'rgb(255 255 255 / 52%)'
const PISTE_VIDE = 'rgb(255 255 255 / 22%)'

export function mergeRanges(ranges: Range[], gap = 0.5): Range[] {
  const out: Range[] = []
  for (const [a, b] of ranges.filter(([a, b]) => Number.isFinite(a) && Number.isFinite(b) && b > a).sort((x, y) => x[0] - y[0])) {
    const last = out[out.length - 1]
    if (last && a <= last[1] + gap) last[1] = Math.max(last[1], b)
    else out.push([a, b])
  }
  return out
}

export function seekTrack(position: number, duration: number, ranges: Range[]): string {
  if (!(duration > 0)) return `linear-gradient(to right, ${PISTE_VIDE} 0 100%)`
  const pct = (s: number) => `${Math.round(Math.min(1, Math.max(0, s / duration)) * 10000) / 100}%`
  const lu = Math.min(duration, Math.max(0, position))
  const stops = [`${PISTE_LUE} 0 ${pct(lu)}`]
  let at = lu
  for (const [a, b] of mergeRanges(ranges)) {
    const from = Math.max(a, at)
    const to = Math.min(b, duration)
    if (to <= from) continue
    if (from > at) stops.push(`${PISTE_VIDE} ${pct(at)} ${pct(from)}`)
    stops.push(`${PISTE_CHARGEE} ${pct(from)} ${pct(to)}`)
    at = to
  }
  if (at < duration) stops.push(`${PISTE_VIDE} ${pct(at)} 100%`)
  return `linear-gradient(to right, ${stops.join(', ')})`
}

export function bufferedAhead(position: number, ranges: Range[]): number {
  const r = mergeRanges(ranges).find(([a, b]) => position >= a - 0.5 && position < b)
  return r ? Math.max(0, r[1] - position) : 0
}

export function clock(sec: number): string {
  const t = Math.max(0, Math.floor(sec))
  const h = Math.floor(t / 3600)
  const m = Math.floor(t / 60) % 60
  const s = String(t % 60).padStart(2, '0')
  return h ? `${h}:${String(m).padStart(2, '0')}:${s}` : `${m}:${s}`
}

export const RACCOURCIS: readonly Shortcut[] = ['toggle', 'back', 'forward', 'louder', 'quieter', 'mute', 'fullscreen', 'skip']

/** Position d'un déplacement demandé, bornée au début et, si elle est connue, à la durée. */
export const borne = (s: number, duree: number) => Math.max(0, duree > 0 ? Math.min(s, duree) : s)

/** Volume après un pas de `d` (le son coupé repart de 0). */
export function pas(volume: number, muet: boolean, d: number): { volume: number; muet: boolean } {
  const v = Math.min(100, Math.max(0, (muet ? 0 : volume) + d))
  return { volume: v, muet: v === 0 }
}

/** Couper ou rétablir le son : un volume réglé à 0 repart à 100. */
export const basculeSon = (volume: number, muet: boolean): { volume: number; muet: boolean } => ({ volume: !muet || volume > 0 ? volume : 100, muet: !muet })
