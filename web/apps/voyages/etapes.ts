import type { Etape, EtapeEntree, Jour, Options, Position, ReglesNuit, TypeEtape } from './api'
import { local, minutesEnHeure } from './formats'
import { enFrance } from '../../socle/carte/geo'

export const TYPES: Record<TypeEtape, string> = { depart: 'Départ', arret: 'Arrêt', passage: 'Passer par', nuit: 'Nuit', destination: 'Arrivée' }
export const OPTIONS_DEFAUT: Options = { eviter_peages: false, eviter_autoroutes: false, eviter_ferries: false }
export const NUIT_DEFAUT: ReglesNuit = { heure_limite: '19:00', conduite_max_min: null, distance_max_km: null, point: null, rayon_km: 15, reprise: '08:00' }
export const REGLES = { heure_limite: '19:00', conduite_max_min: 420, distance_max_km: 600 }

export function heureNuit(depart: string, arrivee: string): string {
  const [a, b] = [local(depart), local(arrivee)]
  const limite = REGLES.heure_limite
  if (a.slice(0, 10) !== b.slice(0, 10) || b.slice(11) > limite) return limite
  const milieu = local(new Date((Date.parse(depart) + Date.parse(arrivee)) / 2).toISOString()).slice(11)
  const [h, m] = milieu.split(':').map(Number)
  return minutesEnHeure(Math.round((h * 60 + m) / 30) * 30)
}

export function titreAuto(v: { titre: string; etapes: { type: TypeEtape; nom: string }[] }): string {
  if (v.titre !== 'Nouveau voyage') return ''
  const de = v.etapes.find((e) => e.type === 'depart')?.nom.trim()
  const a = v.etapes.find((e) => e.type === 'destination')?.nom.trim()
  return de && a ? `${de}, ${a}`.slice(0, 120) : ''
}

export function versEntree(e: Etape | EtapeEntree): EtapeEntree {
  const s: EtapeEntree = { type: e.type, nom: e.nom, lat: e.lat, lon: e.lon }
  if (e.id) s.id = e.id
  if (e.type === 'depart') { s.depart_at = e.depart_at ?? null; s.options = e.options ?? OPTIONS_DEFAUT; s.peage_manuel_cents = e.peage_manuel_cents ?? null }
  if (e.type === 'arret') s.duree_min = e.duree_min ?? 20
  if (e.type === 'nuit') { s.nuit = e.nuit ?? NUIT_DEFAUT; s.hotel = e.hotel; s.options = e.options ?? OPTIONS_DEFAUT; s.peage_manuel_cents = e.peage_manuel_cents ?? null }
  return s
}

export function nouvelleEtape(type: TypeEtape, lieu: (Position & { nom: string }) | null): EtapeEntree {
  return versEntree({ type, nom: lieu?.nom ?? '', lat: lieu?.lat ?? null, lon: lieu?.lon ?? null, depart_at: null, duree_min: 20, nuit: NUIT_DEFAUT, hotel: { prix_nuit_cents: null, nuits: 1, lien: '' }, options: OPTIONS_DEFAUT })
}

export function joursDesEtapes<T extends { type: TypeEtape }>(etapes: T[]): T[][] {
  const jours: T[][] = [[]]
  for (const e of etapes) {
    jours[jours.length - 1].push(e)
    if (e.type === 'nuit') jours.push([e])
  }
  return jours.filter((j, i) => i === 0 || j.length > 1 || etapes.at(-1)?.type === 'nuit')
}

export function typeParDefaut(etapes: { type: TypeEtape }[]): TypeEtape {
  if (!etapes.length) return 'depart'
  if (!etapes.some((e) => e.type === 'destination')) return 'destination'
  return 'arret'
}

export function typesPossibles(etapes: { type: TypeEtape }[], edition?: TypeEtape): TypeEtape[] {
  if (edition === 'depart' || !etapes.length) return ['depart']
  const destination = etapes.some((e) => e.type === 'destination') && edition !== 'destination'
  return (['arret', 'passage', 'nuit', 'destination'] as TypeEtape[]).filter((t) => t !== 'destination' || !destination)
}

export function insertion(etapes: { type: TypeEtape }[], type: TypeEtape, jour: number): number {
  if (type === 'depart') return 0
  if (type === 'destination') return etapes.length
  const fin = etapes.findIndex((e) => e.type === 'destination')
  const avantFin = fin < 0 ? etapes.length : fin
  if (type === 'nuit') return avantFin
  let k = 0
  for (let i = 0; i < etapes.length; i++) {
    if (i > 0 && etapes[i].type === 'nuit') { if (k === jour) return i; k++ }
  }
  return avantFin
}

export function manques(etapes: EtapeEntree[]): string[] {
  const m: string[] = []
  if (!etapes.length || etapes[0].type !== 'depart') m.push('Ajoute un départ.')
  else if (!etapes[0].depart_at) m.push('Indique la date et l’heure du départ.')
  if (etapes.length && etapes.at(-1)?.type !== 'destination') m.push('Ajoute une arrivée.')
  for (let i = 0; i < etapes.length; i++) {
    const e = etapes[i]
    const fixe = e.lat != null && e.lon != null
    if (fixe && !enFrance({ lat: e.lat!, lon: e.lon! })) m.push(`« ${e.nom || TYPES[e.type]} » est hors de France.`)
    if (e.type !== 'nuit' && !fixe) m.push(`Place « ${e.nom || TYPES[e.type]} » sur la carte.`)
    if (e.type === 'nuit' && !fixe && !e.nuit?.heure_limite && !e.nuit?.conduite_max_min && !e.nuit?.distance_max_km && !e.nuit?.point) m.push('Une nuit sans lieu a besoin d’au moins une règle.')
    if (e.type === 'nuit' && etapes[i + 1]?.type === 'nuit') m.push('Deux nuits ne peuvent pas se suivre.')
  }
  if (etapes.length > 60) m.push('60 étapes au plus.')
  return m
}

export interface HeureEtape { heure: string; jour: number }

export function heuresDesEtapes(jours: Jour[]): Map<string, HeureEtape> {
  const h = new Map<string, HeureEtape>()
  for (const j of jours) {
    if (!h.has(j.depart.etape_id)) h.set(j.depart.etape_id, { heure: j.depart.heure, jour: j.index })
    for (const p of j.passages) h.set(p.etape_id, { heure: p.arrivee, jour: j.index })
    if (j.nuit) h.set(j.nuit.etape_id, { heure: j.nuit.heure, jour: j.index })
    else h.set(j.arrivee.etape_id, { heure: j.arrivee.heure, jour: j.index })
  }
  return h
}

export const debutDuJour = (etapes: Etape[], jour: number): Etape | undefined => joursDesEtapes(etapes)[jour]?.[0]
