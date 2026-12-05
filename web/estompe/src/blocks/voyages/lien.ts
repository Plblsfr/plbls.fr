import { hrefs } from '../../lib/route.svelte'
import { km } from './formats'

const MOTIF = /#\/voyages\/partage\/([0-9a-f-]{36})(?![0-9a-f-])/i

export function lienVoyage(contenu: string): string | null {
  const m = MOTIF.exec(contenu)
  return m ? m[1].toLowerCase() : null
}

export const lienPartage = (id: string) => `${location.origin}${location.pathname}${hrefs.voyages('partage', id.toLowerCase())}`

export function contenuPartage(v: { id: string; titre: string; jours: number; distance_m: number }, message = ''): string {
  const ligne = `🚗 ${v.titre} · ${v.jours} jour${v.jours > 1 ? 's' : ''} · ${km(v.distance_m).replace(/\u00a0/g, ' ')}`
  return [message.trim(), ligne, lienPartage(v.id)].filter(Boolean).join('\n')
}
