import type { Calcul, Position } from './api'
import { config } from '../../socle/lib/config'
import { enFrance } from '../../socle/carte/geo'

export const GEOCODAGE = `${config.geopfUrl}/geocodage`

export interface Lieu extends Position { nom: string; detail: string; ville: string }

interface Proprietes { label?: string; name?: string | string[]; city?: string | string[]; context?: string; depcode?: string[]; category?: string[]; score?: number; type?: string }
interface Reponse { features?: { geometry?: { coordinates?: [number, number] }; properties?: Proprietes }[] }
type Genre = 'commune' | 'lieu' | 'adresse'

export function lireLieux(r: Reponse): (Lieu & { genre: Genre })[] {
  return (r.features ?? []).flatMap((f) => {
    const [lon, lat] = f.geometry?.coordinates ?? []
    const p = f.properties ?? {}
    if (typeof lat !== 'number' || typeof lon !== 'number' || !enFrance({ lat, lon })) return []
    if (p.category && ((p.score ?? 1) < 0.5 || p.category.includes('lieu-dit habité'))) return []
    const genre: Genre = p.type === 'municipality' || p.category?.includes('commune') ? 'commune' : p.category ? 'lieu' : 'adresse'
    const ville = [p.city].flat().at(-1) ?? ''
    const nom = (genre === 'commune' && ville) || [p.name].flat()[0] || p.label || ville
    const departement = p.context?.split(',').slice(0, 2).join(',').trim() || p.depcode?.[0] || ''
    const detail = [genre === 'commune' ? '' : ville, departement].filter(Boolean).join(' · ')
    return nom ? [{ genre, nom, detail, ville: ville || nom, lat, lon }] : []
  })
}

export function rangerLieux(texte: string, adresses: (Lieu & { genre: Genre })[], connus: (Lieu & { genre: Genre })[]): Lieu[] {
  const ordre: Genre[] = /^\d/.test(texte) ? ['adresse', 'commune', 'lieu'] : ['commune', 'lieu', 'adresse']
  const tous = [...adresses, ...connus].sort((a, b) => ordre.indexOf(a.genre) - ordre.indexOf(b.genre))
  const pareil = (a: Lieu, b: Lieu) => a.nom.toLowerCase() === b.nom.toLowerCase() && Math.abs(a.lat - b.lat) < 0.1 && Math.abs(a.lon - b.lon) < 0.1
  return tous.filter((l, i) => tous.findIndex((x) => pareil(x, l)) === i).slice(0, 6).map(({ genre: _, ...l }) => l)
}

const appel = async (chemin: string, signal?: AbortSignal) => {
  const r = await fetch(`${GEOCODAGE}${chemin}`, { signal: signal ? AbortSignal.any([signal, AbortSignal.timeout(10_000)]) : AbortSignal.timeout(10_000) })
  if (!r.ok) throw new Error(`géocodage ${r.status}`)
  return lireLieux(await r.json())
}

export async function chercherLieux(texte: string, signal?: AbortSignal): Promise<Lieu[]> {
  const q = { q: texte, limit: '5', autocomplete: '1' }
  const [adresses, connus] = await Promise.all([appel(`/search?${new URLSearchParams(q)}`, signal), appel(`/search?${new URLSearchParams({ ...q, index: 'poi' })}`, signal).catch(() => [])])
  signal?.throwIfAborted()
  return rangerLieux(texte, adresses, connus)
}

export const nommerPoint = async (p: Position): Promise<string> => {
  const chez = async (index: string) => (await appel(`/reverse?${new URLSearchParams({ lat: String(p.lat), lon: String(p.lon), limit: '1', index })}`))[0]?.ville ?? ''
  try { return (await chez('address')) || (await chez('parcel')) } catch { return '' }
}

export async function nommerNuits(c: Calcul, nommer = nommerPoint): Promise<Calcul> {
  const noms = await Promise.all(c.jours.map((j) => (j.nuit && !j.nuit.fixee && !j.arrivee.nom ? Promise.race([nommer(j.nuit), new Promise<string>((ok) => setTimeout(ok, 2000, ''))]) : '')))
  if (!noms.some(Boolean)) return c
  return { ...c, jours: c.jours.map((j, i) => ({ ...j, arrivee: noms[i] ? { ...j.arrivee, nom: noms[i] } : j.arrivee, depart: noms[i - 1] && !j.depart.nom ? { ...j.depart, nom: noms[i - 1] } : j.depart })) }
}
