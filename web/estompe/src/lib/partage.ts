import { lienPublic } from './config'
import { hrefs } from './route.svelte'
import { servicesInscrits } from '../socle/registre'

export type GenrePartage = 'note' | 'dossier' | (string & {})

const GRIFFON: Record<string, string> = { note: 'Je t’ai partagé une note', dossier: 'Je t’ai partagé un dossier de notes' }

const parService = (genre: GenrePartage) => servicesInscrits().find((s) => s.partages?.[genre])

const motif = () => {
  const chemins = [...Object.keys(GRIFFON).map((g) => `griffon/${g}`), ...servicesInscrits().flatMap((s) => Object.keys(s.partages ?? {}).map((g) => `${s.id}/${g}`))]
  return new RegExp(`\\S*#/(${chemins.join('|')})/([0-9a-f-]{36})(?![0-9a-f-])\\S*`, 'i')
}

export function lienPartage(contenu: string): { genre: GenrePartage; id: string } | null {
  const m = motif().exec(contenu)
  return m ? { genre: m[1].toLowerCase().split('/')[1], id: m[2].toLowerCase() } : null
}

export const partageInscrit = (genre: GenrePartage) => {
  const s = parService(genre)
  return s?.configure() ? s.partages![genre] : undefined
}

export const hrefPartage = (genre: GenrePartage, id: string) => {
  const s = parService(genre)
  return s ? `${s.adresse}/${genre}/${encodeURIComponent(id)}` : hrefs.griffon(genre, id)
}

export const contenuPartage = (genre: GenrePartage, id: string, nom: string) => `${GRIFFON[genre] ?? parService(genre)?.partages?.[genre].phrase} : ${nom.replace(/\s+/g, ' ')}\n${lienPublic(hrefPartage(genre, id))}`

export const sansLienPartage = (contenu: string) => contenu.replace(motif(), '').replace(/\n{3,}/g, '\n\n').trim()
