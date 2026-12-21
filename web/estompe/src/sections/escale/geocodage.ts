import type { Position } from './api'
import { enFrance } from './geo'

export const GEOCODAGE = 'https://data.geopf.fr/geocodage'

export interface Lieu extends Position { nom: string; detail: string; ville: string }

interface Reponse { features?: { geometry?: { coordinates?: [number, number] }; properties?: { label?: string; name?: string; city?: string; postcode?: string; context?: string; type?: string } }[] }

export function lireLieux(r: Reponse): Lieu[] {
  return (r.features ?? []).flatMap((f) => {
    const [lon, lat] = f.geometry?.coordinates ?? []
    const p = f.properties ?? {}
    if (typeof lat !== 'number' || typeof lon !== 'number' || !enFrance({ lat, lon })) return []
    const nom = p.type === 'municipality' ? (p.city || p.name || p.label || '') : (p.name || p.label || '')
    const detail = [p.type === 'municipality' ? '' : p.city, p.context?.split(',').slice(0, 2).join(',').trim()].filter(Boolean).join(' · ')
    return nom ? [{ nom, detail, ville: p.city || nom, lat, lon }] : []
  })
}

const appel = async (chemin: string, signal?: AbortSignal): Promise<Lieu[]> => {
  const r = await fetch(`${GEOCODAGE}${chemin}`, { signal: signal ? AbortSignal.any([signal, AbortSignal.timeout(10_000)]) : AbortSignal.timeout(10_000) })
  if (!r.ok) throw new Error(`géocodage ${r.status}`)
  return lireLieux(await r.json())
}

export const chercherLieux = (texte: string, signal?: AbortSignal) => appel(`/search?${new URLSearchParams({ q: texte, limit: '5', autocomplete: '1' })}`, signal)

export const nommerPoint = async (p: Position): Promise<string> => {
  try { return (await appel(`/reverse?${new URLSearchParams({ lat: String(p.lat), lon: String(p.lon), limit: '1' })}`))[0]?.ville ?? '' } catch { return '' }
}
