import { confirmer, saisir, type MenuItem } from '@plbls/ui-svelte'
import { flushSync } from 'svelte'
import { hrefs, router } from '../../lib/route.svelte'
import { notify } from '../../lib/ui'
import type { Dossier, Note } from './api'
import { griffon } from './griffon.svelte'
import { hrefDossier, hrefNote, vueDe } from './vues'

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

export const panneau = $state<{ fenetre: { type: 'deplacer' | 'partager'; genre: 'note' | 'folder'; id: string } | null; ouverts: Record<string, boolean> }>({ fenetre: null, ouverts: {} })

function ici() {
  const r = router.page
  return r.name === 'griffon' ? { vue: vueDe(r.section, r.id), id: r.id } : { vue: 'accueil' as const, id: undefined }
}

export function dossierActif(): string | null {
  const { vue, id } = ici()
  return vue === 'dossier' ? (id ?? null) : vue === 'note' && id ? (griffon.notes[id]?.folder_id ?? null) : null
}

export function nouvelleNote(dossier: string | null = dossierActif(), titre = '') {
  const d = dossier && griffon.dossiers[dossier]?.role !== 'read' ? dossier : null
  const href = hrefNote(griffon.creerNote(d, titre))
  router.go(href)
  flushSync()
  document.querySelector<HTMLElement>('.grf-note-titre')?.focus()
}

export async function demanderDossier(parent: string | null): Promise<string | null> {
  const nom = await saisir({ titre: parent ? 'Nouveau sous-dossier' : 'Nouveau dossier', action: 'Créer', saisie: { label: 'Nom du dossier' } })
  if (!nom?.trim()) return null
  const d = griffon.creerDossier(parent, nom.trim().slice(0, 200))
  if (parent) panneau.ouverts = { ...panneau.ouverts, [parent]: true }
  return d
}

export async function nouveauDossier(parent: string | null) {
  const d = await demanderDossier(parent)
  if (d) router.go(hrefDossier(d))
}

async function renommer(d: Dossier) {
  const nom = await saisir({ titre: 'Renommer le dossier', action: 'Renommer', saisie: { label: 'Nom du dossier', valeur: d.name } })
  if (nom?.trim()) griffon.renommerDossier(d.id, nom.trim().slice(0, 200))
}

async function supprimerDossier(d: Dossier) {
  const { vue, id } = ici()
  const dedans = vue === 'dossier' && griffon.descendants(d.id).has(id ?? '')
  if (await jeter(d) && dedans) apresJet(d.parent_id)
}

export function menuDossier(d: Dossier): MenuItem[] {
  if (d.deleted_at) return d.role === 'owner' ? [{ label: 'Restaurer', run: () => recuperer(d) }] : []
  const items: MenuItem[] = []
  if (d.role !== 'read') {
    items.push({ label: 'Écrire une note ici', run: () => nouvelleNote(d.id) }, { label: 'Nouveau sous-dossier', run: () => void nouveauDossier(d.id) })
    items.push({ label: 'Renommer…', sep: true, run: () => void renommer(d) }, { label: 'Déplacer…', run: () => (panneau.fenetre = { type: 'deplacer', genre: 'folder', id: d.id }) })
  }
  if (d.role === 'owner') items.push({ label: 'Partager…', run: () => (panneau.fenetre = { type: 'partager', genre: 'folder', id: d.id }) })
  if (d.role !== 'read') items.push({ label: 'Mettre à la corbeille', danger: true, sep: true, run: () => void supprimerDossier(d) })
  return items
}

export function menuNote(n: Note): MenuItem[] {
  const ouvrir = { label: 'Ouvrir', run: () => router.go(hrefNote(n.id)) }
  if (n.deleted_at) return n.role === 'owner' ? [ouvrir, { label: 'Restaurer', run: () => recuperer(n) }] : [ouvrir]
  const items: MenuItem[] = [ouvrir]
  if (n.role !== 'read') items.push({ label: 'Déplacer…', run: () => (panneau.fenetre = { type: 'deplacer', genre: 'note', id: n.id }) })
  if (n.role === 'owner') items.push({ label: 'Partager…', run: () => (panneau.fenetre = { type: 'partager', genre: 'note', id: n.id }) })
  if (n.role !== 'read') items.push({ label: 'Mettre à la corbeille', danger: true, sep: true, run: () => void jeter(n) })
  return items
}
