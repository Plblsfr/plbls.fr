import { confirmer, type MenuItem } from '@plbls/ui-svelte'
import { hrefs, router } from '../../socle/lib/route.svelte'
import { telecharger } from '../../socle/lib/telechargements.svelte'
import { notify } from '../../socle/lib/ui'
import { atelier } from './atelier.svelte'
import { ESPACE_IA, direErreur, type Genre, type Production } from './ia'
import { appeler, ia, texteErreur } from './ia.svelte'

export type Element = Pick<Production, 'genre' | 'id' | 'titre' | 'format'>

export const direEchec = (e: unknown) => {
  const dit = direErreur(texteErreur(e))
  if (dit) notify.fail(dit.texte)
}

const QUESTIONS = {
  discussion: { titre: 'Supprimer la discussion', message: (t: string) => `Supprimer définitivement « ${t} » ?` },
  atelier: { titre: 'Supprimer la session', message: (t: string) => `Supprimer « ${t} » de l’Atelier ? Les fichiers du projet ne sont pas touchés.` },
  image: { titre: 'Supprimer l’image', message: () => 'Supprimer définitivement cette image ?' },
  video: { titre: 'Supprimer la vidéo', message: () => 'Supprimer définitivement cette vidéo ?' },
}

export async function supprimer(p: Element): Promise<boolean> {
  const q = QUESTIONS[p.genre]
  if (!(await confirmer({ titre: q.titre, message: q.message(p.titre), action: 'Supprimer', destructif: true }))) return false
  try {
    await (p.genre === 'discussion' ? ia.supprimerConversation(p.id) : p.genre === 'atelier' ? atelier.supprimer(p.id) : p.genre === 'image' ? ia.supprimerImage(p.id) : ia.supprimerVideo(p.id))
  } catch (e) {
    direEchec(e)
    return false
  }
  const r = router.current
  const ici = r.name === 'space' && r.space === ESPACE_IA ? r.section : undefined
  if (ici === `c-${p.id}`) router.go(hrefs.space(ESPACE_IA))
  if (ici === `a-${p.id}`) router.go(hrefs.space(ESPACE_IA, 'atelier'))
  return true
}

const nomFichier = (titre: string) => titre.replace(/[\\/:*?"<>|\p{Cc}]+/gu, ' ').replace(/\s+/g, ' ').trim().slice(0, 60).trim() || 'image'

export async function fichierCree(p: Element): Promise<File> {
  const type = p.genre === 'video' ? (p.format?.includes('/') ? p.format : `video/${p.format ?? 'webm'}`) : 'image/png'
  const brut = await appeler<ArrayBuffer>('ia_lire', { nom: p.id })
  return new File([brut], `${nomFichier(p.titre)}.${type.split('/')[1]}`, { type })
}

export async function enregistrer(p: Element) {
  try {
    const f = await fichierCree(p)
    await telecharger({ blob: f, nom: f.name })
  } catch (e) {
    direEchec(e)
  }
}

export const menu = (p: Element): MenuItem[] => [
  ...(p.genre === 'image' || p.genre === 'video' ? [{ label: 'Enregistrer', run: () => void enregistrer(p) }] : []),
  { label: 'Supprimer', danger: true, run: () => void supprimer(p) },
]

export function ouvrirModeles(genre: Genre) {
  ia.vues.genre = genre
  ia.vues.modele = ''
  router.go(hrefs.space(ESPACE_IA, 'modeles'))
}

export async function copier(texte: string) {
  try {
    await navigator.clipboard.writeText(texte)
    notify.ok('Copié')
  } catch {
    notify.fail('La copie n’a pas marché.')
  }
}
