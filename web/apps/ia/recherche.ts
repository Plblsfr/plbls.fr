import type { ContenuEspace, PageEspace } from '../../socle/lib/platform'
import { hrefs, router } from '../../socle/lib/route.svelte'
import { atelier } from './atelier.svelte'
import { ESPACE_IA, productions, type GenreProduction } from './ia'
import { ia } from './ia.svelte'

const GENRES: Record<GenreProduction, string> = { discussion: 'Discussion', image: 'Image', video: 'Vidéo', atelier: 'Atelier' }

export const pagesIa = (): PageEspace[] => [
  { label: 'Bibliothèque', section: 'bibliotheque', mots: 'discussions créations' },
  ...(ia.etat?.images.disponible === false ? [] : [{ label: 'Images', section: 'images', mots: 'créer dessin photo' }, { label: 'Vidéos', section: 'videos', mots: 'créer' }]),
  ...(ia.etat?.outils && atelier.etat?.disponible ? [{ label: 'Atelier', section: 'atelier' }] : []),
  { label: 'Modèles', section: 'modeles', mots: 'installer' },
  { label: 'Réglages de l’IA', section: 'parametres', mots: 'paramètres code verrouillage', reglage: true },
]

export async function contenusIa(): Promise<ContenuEspace[]> {
  if (!ia.etat) await ia.actualiser()
  if (!ia.ouvert) return []
  return productions(ia.index, ia.etat?.outils && atelier.etat?.disponible ? atelier.index.sessions : [])
    .map((p) => ({ id: p.cle, titre: p.titre, detail: GENRES[p.genre], ouvrir: () => router.go(hrefs.space(ESPACE_IA, p.section)) }))
}
