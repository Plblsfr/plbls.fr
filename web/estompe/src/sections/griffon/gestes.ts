import { confirmer } from '@plbls/ui-svelte'
import { hrefs, router } from '../../lib/route.svelte'
import { notify } from '../../lib/ui'
import type { Dossier, Note } from './api'
import { griffon } from './griffon.svelte'
import { hrefDossier, hrefNote } from './vues'

const nomDe = (x: Note | Dossier) => ('name' in x ? x.name : x.title || 'Sans titre')
const lieu = (parent: string | null | undefined) => (parent ? griffon.dossiers[parent]?.name : '') || 'Mes notes'

export function recuperer(x: Note | Dossier) {
  if ('name' in x) {
    griffon.restaurerDossier(x.id)
    notify.ok(`Le dossier « ${x.name} » est revenu dans ${lieu(griffon.dossiers[x.id]?.parent_id)}.`, { label: 'Ouvrir', run: () => router.go(hrefDossier(x.id)) })
  } else {
    griffon.restaurerNote(x.id)
    notify.ok(`« ${nomDe(x)} » est revenue dans ${lieu(griffon.notes[x.id]?.folder_id)}.`, { label: 'Ouvrir', run: () => router.go(hrefNote(x.id)) })
  }
}

export async function jeter(x: Note | Dossier): Promise<boolean> {
  const dossier = 'name' in x
  if (x.role !== 'owner') {
    const ok = await confirmer({ titre: `Mettre « ${nomDe(x)} » à la corbeille ?`, message: `Elle ira dans la corbeille de la personne qui la partage : toi, tu ne pourras plus la reprendre.${dossier ? ' Ses sous-dossiers et ses notes partent avec.' : ''}`, action: 'Mettre à la corbeille', destructif: true })
    if (!ok) return false
  }
  const revenir = location.hash
  if (dossier) griffon.supprimerDossier(x.id)
  else griffon.supprimerNote(x.id)
  if (x.role !== 'owner') notify.ok(`« ${nomDe(x)} » est à la corbeille.`)
  else notify.annulable(dossier ? `Le dossier « ${x.name} » et ses notes sont à la corbeille.` : `« ${nomDe(x)} » est à la corbeille.`, () => {
    let id = x.id
    if (dossier) griffon.restaurerDossier(id)
    else if (griffon.notes[id]) griffon.restaurerNote(id)
    else id = griffon.creerNote(x.folder_id, x.title, x.content)
    if (revenir === (dossier ? hrefDossier(x.id) : hrefNote(x.id))) router.go(dossier ? hrefDossier(id) : hrefNote(id))
  })
  return true
}

export const apresJet = (parent: string | null) => router.remonter(parent && griffon.dossiers[parent] && !griffon.dossiers[parent].deleted_at ? hrefDossier(parent) : hrefs.griffon())
