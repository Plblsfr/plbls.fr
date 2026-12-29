import { lienPublic } from './config'
import { servicesInscrits } from '../socle/registre'

const parService = (genre: string) => servicesInscrits().find((s) => s.partages?.[genre] || s.cartes?.[genre])

const motif = () => {
  const chemins = servicesInscrits().flatMap((s) => Object.keys({ ...s.partages, ...s.cartes }).map((g) => `${s.id}/${g}`))
  return new RegExp(`\\S*#/(${chemins.join('|')})/([0-9a-f-]{36})(?![0-9a-f-])\\S*`, 'i')
}

export function lienPartage(contenu: string): { genre: string; id: string } | null {
  const m = motif().exec(contenu)
  return m ? { genre: m[1].toLowerCase().split('/')[1], id: m[2].toLowerCase() } : null
}

export const partageInscrit = (genre: string) => {
  const s = parService(genre)
  return s?.configure() ? s.partages?.[genre] : undefined
}

export const carteInscrite = (genre: string) => {
  const s = parService(genre)
  return s?.cartes?.[genre] && { service: s.id, Carte: s.cartes[genre] }
}

export const hrefPartage = (genre: string, id: string) => `${parService(genre)!.adresse}/${genre}/${encodeURIComponent(id)}`

export const contenuPartage = (genre: string, id: string, nom: string) => `${parService(genre)!.partages![genre].phrase} : ${nom.replace(/\s+/g, ' ')}\n${lienPublic(hrefPartage(genre, id))}`

export const sansLienPartage = (contenu: string) => contenu.replace(motif(), '').replace(/\n{3,}/g, '\n\n').trim()
