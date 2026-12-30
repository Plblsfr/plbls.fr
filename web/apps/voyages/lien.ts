import { hrefVoyages } from './adresses'
import { lienPublic } from '../../socle/lib/config'
import { km } from './formats'

export const lienPartage = (id: string) => lienPublic(hrefVoyages('partage', id.toLowerCase()))

export function contenuPartage(v: { id: string; titre: string; jours: number; distance_m: number }, message = ''): string {
  const ligne = `🚗 ${v.titre} · ${v.jours} jour${v.jours > 1 ? 's' : ''} · ${km(v.distance_m).replace(/\u00a0/g, ' ')}`
  return [message.trim(), ligne, lienPartage(v.id)].filter(Boolean).join('\n')
}
