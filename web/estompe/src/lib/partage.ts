import { lienPublic } from './config'
import { hrefs } from './route.svelte'

export type GenrePartage = 'note' | 'dossier' | 'album'

const MOTIF = /\S*#\/(?:griffon\/(note|dossier)|pellicule\/(album))\/([0-9a-f-]{36})(?![0-9a-f-])\S*/i

export function lienPartage(contenu: string): { genre: GenrePartage; id: string } | null {
  const m = MOTIF.exec(contenu)
  return m ? { genre: (m[1] ?? m[2]).toLowerCase() as GenrePartage, id: m[3].toLowerCase() } : null
}

export const hrefPartage = (genre: GenrePartage, id: string) => (genre === 'album' ? hrefs.pellicule('album', id) : hrefs.griffon(genre, id))

const PHRASES: Record<GenrePartage, string> = { note: 'Je t’ai partagé une note', dossier: 'Je t’ai partagé un dossier de notes', album: 'Je t’ai partagé un album' }

export const contenuPartage = (genre: GenrePartage, id: string, nom: string) => `${PHRASES[genre]} : ${nom.replace(/\s+/g, ' ')}\n${lienPublic(hrefPartage(genre, id))}`

export const sansLienPartage = (contenu: string) => contenu.replace(MOTIF, '').replace(/\n{3,}/g, '\n\n').trim()
