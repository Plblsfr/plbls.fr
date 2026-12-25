import { DELAI_RELANCE } from '@plbls/ui-svelte'
import { ApiError } from '../../lib/api'
import type { Cible } from '../../components/Partager.svelte'
import { platform } from '../../lib/platform'
import { conflit, FICHIER_MAX, griffonApi, horsLigne, message, type ClientGriffon, type Dossier, type Genre, type Note, type PartageDonne, type PartageRecu, type Partages, type Resultat, type Role, type Synchro, TYPES_FICHIER } from './api'
import { depotPour, type Depot, type Refus, type RefusFichier } from './depot'
import { ajouter, apresEcriture, creationEnAttente, enAttente, fusionner, reorienter, type Base, type Operation } from './file'
import { epurer, FICHIER, LOCAL, liens, nouvelId, tags } from './format'

export const DELAI_ECRITURE = 800
export const PERIODE_SYNCHRO = 60_000

export type EtatReseau = 'inconnu' | 'en-ligne' | 'hors-ligne'

export interface Options {
  depot?: (sub: string) => Depot
  appareil?: () => string
  minuteur?: (f: () => void, ms: number) => unknown
  annuler?: (t: unknown) => void
}

export const sansAccents = (s: string) => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()

export function chercherLocalement(notes: Note[], q: string, tag?: string): Resultat[] {
  const mots = sansAccents(q).split(/\s+/).filter(Boolean)
  return notes
    .filter((n) => !n.deleted_at && (!tag || n.tags.includes(tag)))
    .filter((n) => {
      const t = sansAccents(`${n.title}\n${n.content}`)
      return mots.every((m) => t.includes(m))
    })
    .sort((a, b) => b.updated_at.localeCompare(a.updated_at))
    .slice(0, 50)
    .map((n) => {
      const texte = epurer(n.content).replace(/\s+/g, ' ')
      const normal = sansAccents(texte)
      const i = mots.length ? normal.indexOf(mots[0]) : -1
      const debut = Math.max(0, i - 60)
      const snippet = i < 0
        ? texte.slice(0, 160)
        : `${debut ? '… ' : ''}${texte.slice(debut, i)}\u{e000}${texte.slice(i, i + mots[0].length)}\u{e001}${texte.slice(i + mots[0].length, i + 120)}`
      return { id: n.id, folder_id: n.folder_id, title: n.title, snippet, tags: n.tags, updated_at: n.updated_at }
    })
}

function raisonDe(e: unknown): string {
  const statut = e instanceof ApiError ? e.status : 0
  if (conflit(e)) return 'cette note a été mise à la corbeille.'
  if (statut === 403) return 'tu ne peux plus modifier cette note.'
  if (e instanceof ApiError && e.code === 'not_found') return 'cette note n’existe plus ou n’est plus partagée avec toi.'
  if (statut === 413) return 'elle est trop longue. Raccourcis-la pour qu’elle soit de nouveau enregistrée.'
  return message(e, 'Griffon les a refusés.')
}

const MO = 1024 * 1024
export const refusAvantEnvoi = (f: File): string =>
  !TYPES_FICHIER.includes(f.type) ? 'Seuls les images PNG, JPEG, GIF, WebP et les PDF peuvent être joints.' : f.size > FICHIER_MAX ? `Il dépasse ${FICHIER_MAX / MO} Mo.` : ''

function raisonFichier(e: unknown): string {
  const statut = e instanceof ApiError ? e.status : 0
  if (statut === 413) return `Il dépasse ${FICHIER_MAX / MO} Mo.`
  if (statut === 400 || statut === 415) return 'Il est vide ou abîmé, ou ce n’est ni une image ni un PDF.'
  if (conflit(e) || statut === 409) return 'Cette note est dans la corbeille.'
  if (statut === 403) return 'Tu ne peux plus modifier cette note.'
  if (statut === 404) return 'Cette note n’existe plus ou n’est plus partagée avec toi.'
  return message(e, 'Griffon l’a refusé.')
}

const maintenant = () => new Date().toISOString()
const parNom = (a: Dossier, b: Dossier) => a.name.localeCompare(b.name, 'fr', { sensitivity: 'base' })
const parDate = (a: Note, b: Note) => b.updated_at.localeCompare(a.updated_at)

export class EtatGriffon {
  notes = $state.raw<Record<string, Note>>({})
  dossiers = $state.raw<Record<string, Dossier>>({})
  file = $state.raw<Operation[]>([])
  curseur = $state(0)
  charge = $state(false)
  lu = $state(false)
  reseau = $state<EtatReseau>('inconnu')
  synchronisation = $state(false)
  erreur = $state('')
  refusFichiers = $state.raw<Record<string, RefusFichier>>({})
  partages = $state.raw<Partages | null>(null)
  erreurPartages = $state('')
  conflits = $state.raw<{ de: string; vers: string; titre: string; ligne?: boolean }[]>([])
  refus = $state.raw<Record<string, Refus>>({})
  sub = $state('')
  private depot: Depot | null = null
  private envoi: Promise<void> | null = null
  private enCours = false
  private synchro: Promise<void> | null = null
  private minuteurEcriture: unknown = null
  private minuteurSauvegarde: unknown = null
  private boucle: unknown = null
  private tour = 0
  private neuve = ''
  private images = new Map<string, Promise<string | null>>()

  constructor(private api: ClientGriffon = griffonApi, private options: Options = {}) {}

  private planifier(f: () => void, ms: number) { return (this.options.minuteur ?? setTimeout)(f, ms) }
  private arreter(t: unknown) { if (t !== null) (this.options.annuler ?? ((x: unknown) => clearTimeout(x as number)))(t) }
  private appareil() { try { return this.options.appareil?.() ?? '' } catch { return '' } }

  liste = $derived(Object.values(this.notes))
  enAttente = $derived(this.file.length)

  async ouvrir(sub: string) {
    if (this.sub === sub && this.charge) { void this.synchroniser(); return }
    this.reinitialiser()
    const tour = this.tour
    this.sub = sub
    this.depot = (this.options.depot ?? depotPour)(sub)
    const e = await this.depot.charger()
    if (tour !== this.tour) return
    if (e) {
      this.notes = Object.fromEntries(e.notes.map((n) => [n.id, n]))
      this.dossiers = Object.fromEntries(e.dossiers.map((d) => [d.id, d]))
      this.file = e.file
      this.refus = e.refus ?? {}
      this.refusFichiers = e.refusFichiers ?? {}
      this.curseur = e.curseur
      this.charge = true
      this.lu = e.curseur > 0
    }
    await this.synchroniser()
    this.charge = true
  }

  demarrerBoucle() {
    if (this.boucle !== null) return
    const tourner = () => {
      this.boucle = this.planifier(() => { void this.synchroniser().finally(tourner) }, this.lu && this.reseau === 'hors-ligne' ? DELAI_RELANCE : PERIODE_SYNCHRO)
    }
    tourner()
  }

  arreterBoucle() { this.arreter(this.boucle); this.boucle = null }

  reinitialiser() {
    this.tour++
    this.arreterBoucle()
    this.arreter(this.minuteurEcriture)
    this.minuteurEcriture = null
    this.notes = {}
    this.dossiers = {}
    this.file = []
    this.curseur = 0
    this.charge = false
    this.lu = false
    this.synchro = null
    this.reseau = 'inconnu'
    this.erreur = ''
    this.partages = null
    this.conflits = []
    this.refus = {}
    this.refusFichiers = {}
    this.sub = ''
    this.neuve = ''
    this.depot = null
    this.images.clear()
  }

  async oublierAppareil() {
    await this.depot?.effacer()
    this.reinitialiser()
  }

  private sauvegarder() {
    this.arreter(this.minuteurSauvegarde)
    this.minuteurSauvegarde = this.planifier(() => { void this.sauvegarderMaintenant() }, 300)
  }

  async sauvegarderMaintenant() {
    this.arreter(this.minuteurSauvegarde)
    this.minuteurSauvegarde = null
    await this.depot?.enregistrer({ curseur: this.curseur, notes: this.liste.filter((n) => n.id !== this.neuve), dossiers: Object.values(this.dossiers), file: this.file, refus: this.refus, refusFichiers: this.refusFichiers })
  }

  private mettreNote(n: Note) { this.notes = { ...this.notes, [n.id]: n } }
  private mettreDossier(d: Dossier) { this.dossiers = { ...this.dossiers, [d.id]: d } }

  private enfiler(op: Operation, attendre = 0) {
    this.file = ajouter(this.file, op, this.enCours)
    this.sauvegarder()
    this.arreter(this.minuteurEcriture)
    this.minuteurEcriture = this.planifier(() => { this.minuteurEcriture = null; void this.envoyer() }, attendre)
  }

  synchroniser(): Promise<void> {
    if (this.synchro) return this.synchro
    const p = this.unTour().finally(() => { if (this.synchro === p) this.synchro = null })
    this.synchro = p
    return p
  }

  private async unTour(): Promise<void> {
    if (!this.sub) return
    const tour = this.tour
    this.synchronisation = true
    try {
      await this.envoyer()
      if (tour !== this.tour || this.reseau === 'hors-ligne') return
      await this.recevoir(this.curseur, tour)
    } finally {
      if (tour === this.tour) this.synchronisation = false
    }
  }

  private async recevoir(depuis: number, tour: number) {
    let s: Synchro
    try { s = await this.api.synchroniser(depuis) } catch (e) {
      if (tour !== this.tour) return
      if (horsLigne(e)) this.reseau = 'hors-ligne'
      else this.erreur = message(e)
      return
    }
    if (tour !== this.tour) return
    this.reseau = 'en-ligne'
    this.lu = true
    this.erreur = ''
    const notes = { ...this.notes }
    const dossiers = { ...this.dossiers }
    for (const d of s.folders) dossiers[d.id] = enAttente(this.file, d.id) && dossiers[d.id] ? { ...d, name: dossiers[d.id].name, parent_id: dossiers[d.id].parent_id } : d
    for (const n of s.notes) {
      const l = notes[n.id]
      if (l && (enAttente(this.file, n.id) || this.refus[n.id])) notes[n.id] = { ...n, title: l.title, content: l.content, folder_id: l.folder_id, tags: l.tags, links: l.links, version: l.version }
      else if (!l || n.version >= l.version) notes[n.id] = n
    }
    const vNotes = new Set(s.visible.notes)
    const vDossiers = new Set(s.visible.folders)
    for (const id of Object.keys(notes)) {
      if (vNotes.has(id) || id === this.neuve || enAttente(this.file, id)) continue
      if (this.refus[id]) notes[id] = { ...notes[id], role: notes[id].deleted_at ? notes[id].role : 'read' }
      else delete notes[id]
    }
    for (const id of Object.keys(dossiers)) if (!vDossiers.has(id) && !creationEnAttente(this.file, id)) delete dossiers[id]
    this.notes = notes
    this.dossiers = dossiers
    this.curseur = s.cursor
    this.sauvegarder()
    const inconnu = s.visible.notes.some((id) => !notes[id]) || s.visible.folders.some((id) => !dossiers[id])
    if (inconnu && depuis > 0) await this.recevoir(0, tour)
  }

  envoyer(): Promise<void> {
    if (this.envoi) return this.envoi
    this.envoi = this.viderFile().finally(() => { this.envoi = null })
    return this.envoi
  }

  private async viderFile() {
    const tour = this.tour
    while (this.file.length && tour === this.tour) {
      const op = this.file[0]
      this.enCours = true
      let fini = true
      try {
        await this.executer(op)
        if (tour !== this.tour) return
        this.reseau = 'en-ligne'
      } catch (e) {
        if (tour !== this.tour) return
        if (horsLigne(e)) { this.reseau = 'hors-ligne'; fini = false }
        else if (!this.resoudre(op, e)) {
          if (op.op === 'creer-note' || op.op === 'ecrire-note') this.refuser(op, e)
          else if (op.op === 'joindre') this.refuserFichier(op, raisonFichier(e), !(e instanceof ApiError && [400, 413, 415].includes(e.status)))
          else this.erreur = message(e, 'Une modification a été refusée par Griffon.')
        }
      } finally {
        this.enCours = false
      }
      if (!fini) break
      this.file = this.file[0] === op ? this.file.slice(1) : this.file.filter((o) => o !== op)
      this.sauvegarder()
    }
  }

  private resoudre(op: Operation, e: unknown): boolean {
    const c = conflit(e)
    if (!c || op.op !== 'ecrire-note') return false
    const dernier = this.notes[op.id]
    if (!c.copy) {
      if (!op.base || !dernier || c.note.deleted_at) return false
      this.reunir(op, op.base, dernier, c.note)
      return true
    }
    const suite = this.file.filter((o) => o !== op)
    const encore = suite.some((o) => o.op === 'ecrire-note' && o.id === op.id)
    this.file = [op, ...reorienter(suite, op.id, c.copy.id, c.copy.version)]
    this.mettreNote(c.note)
    this.mettreNote(encore && dernier ? { ...c.copy, content: dernier.content, tags: dernier.tags, links: dernier.links } : c.copy)
    this.conflits = [...this.conflits, { de: op.id, vers: c.copy.id, titre: c.copy.title }]
    return true
  }

  private reunir(op: Operation, base: Base, mien: Note, leur: Note) {
    const suite = this.file.filter((o) => o !== op && !(o.op === 'ecrire-note' && o.id === op.id))
    const r = fusionner(base, mien, leur)
    if (r) {
      const note = { ...leur, ...r, tags: tags(r.content), links: liens(r.content) }
      this.mettreNote(note)
      const reste = r.title === leur.title && r.content === leur.content && r.folder_id === leur.folder_id
      const ecriture: Operation[] = reste ? [] : [{ op: 'ecrire-note', id: op.id, ...r, version: leur.version, base: { title: leur.title, content: leur.content, folder_id: leur.folder_id } }]
      this.file = [op, ...ecriture, ...suite]
      return
    }
    this.file = [op, ...suite]
    this.mettreNote(leur)
    const dossier = mien.folder_id && this.dossiers[mien.folder_id] && this.dossiers[mien.folder_id].role !== 'read' ? mien.folder_id : null
    const heure = new Date().toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })
    const titre = `${(mien.title || 'Sans titre').slice(0, 260)} (ta version de ${heure})`
    const copie = this.creerNote(dossier, titre, mien.content)
    this.conflits = [...this.conflits, { de: op.id, vers: copie, titre, ligne: true }]
  }

  private refuser(op: Operation & { op: 'creer-note' | 'ecrire-note' }, e: unknown) {
    const n = this.notes[op.id]
    if (!n) return
    const code = e instanceof ApiError ? e.code : ''
    const supprimee = conflit(e)?.note.deleted_at
    if (supprimee) this.mettreNote({ ...n, deleted_at: supprimee })
    else if (code === 'read_only' || (code === 'not_found' && op.op === 'ecrire-note')) this.mettreNote({ ...n, role: 'read' })
    else if (code.startsWith('folder') && op.op === 'ecrire-note' && op.base) this.mettreNote({ ...n, folder_id: op.base.folder_id })
    const base = this.refus[op.id]?.base ?? (op.op === 'ecrire-note' ? op.base : undefined)
    this.refus = { ...this.refus, [op.id]: { raison: raisonDe(e), base } }
  }

  private refuserFichier(op: Operation & { op: 'joindre' }, raison: string, reessayer: boolean) {
    this.refusFichiers = { ...this.refusFichiers, [`${LOCAL}${op.local}`]: { note: op.id, nom: op.nom, type: op.type, raison, reessayer } }
    this.sauvegarder()
  }

  private oublierRefusFichier(src: string) {
    const { [src]: _, ...reste } = this.refusFichiers
    this.refusFichiers = reste
    this.sauvegarder()
  }

  reessayerFichier(src: string) {
    const r = this.refusFichiers[src]
    if (!r) return
    this.oublierRefusFichier(src)
    this.enfiler({ op: 'joindre', id: r.note, local: src.slice(LOCAL.length), nom: r.nom, type: r.type })
  }

  async retirerFichier(src: string) {
    this.oublierRefusFichier(src)
    await this.depot?.oublierImage(src.slice(LOCAL.length))
  }

  private oublierRefus(id: string) {
    if (!this.refus[id]) return
    const reste = { ...this.refus }
    delete reste[id]
    this.refus = reste
    this.sauvegarder()
  }

  garderMonTexte(id: string): string {
    const n = this.notes[id]
    const copie = this.creerNote(null, n.title, n.content)
    this.oublierRefus(id)
    void this.synchroniser().then(() => { this.curseur = 0; return this.synchroniser() })
    return copie
  }

  private async executer(op: Operation) {
    switch (op.op) {
      case 'creer-note': {
        const n = await this.api.creerNote({ id: op.id, folder_id: op.folder_id, title: op.title, content: op.content })
        this.apresNote(n)
        return
      }
      case 'ecrire-note': {
        const n = await this.api.ecrireNote(op.id, { title: op.title, content: op.content, folder_id: op.folder_id, version: op.version, device: this.appareil() || undefined, merge: op.base ? true : undefined })
        this.apresNote(n)
        return
      }
      case 'supprimer-note': await this.api.supprimerNote(op.id); return
      case 'restaurer-note': this.apresNote(await this.api.restaurerNote(op.id)); return
      case 'creer-dossier': this.apresDossier(await this.api.creerDossier({ id: op.id, parent_id: op.parent_id, name: op.name })); return
      case 'modifier-dossier': {
        const m: { name?: string; parent_id?: string | null } = {}
        if (op.name !== undefined) m.name = op.name
        if (op.parent_id !== undefined) m.parent_id = op.parent_id
        this.apresDossier(await this.api.modifierDossier(op.id, m))
        return
      }
      case 'supprimer-dossier': await this.api.supprimerDossier(op.id); return
      case 'restaurer-dossier': this.apresDossier(await this.api.restaurerDossier(op.id)); return
      case 'joindre': {
        const blob = await this.depot?.image(op.local)
        if (!blob) { this.refuserFichier(op, 'Il n’est plus sur cet appareil. Joins-le de nouveau.', false); return }
        const f = await this.api.joindre(op.id, blob, op.nom)
        await this.depot?.garderImage(f.id, blob)
        await this.depot?.oublierImage(op.local)
        this.remplacerReference(`${LOCAL}${op.local}`, `${FICHIER}${f.id}`)
        return
      }
    }
  }

  private apresNote(n: Note) {
    this.oublierRefus(n.id)
    const reste = this.file.slice(1)
    if (enAttente(reste, n.id) && this.notes[n.id]) {
      const l = this.notes[n.id]
      this.mettreNote({ ...n, title: l.title, content: l.content, folder_id: l.folder_id, tags: l.tags, links: l.links })
      this.file = [this.file[0], ...apresEcriture(reste, n.id, n.version, { title: n.title, content: n.content, folder_id: n.folder_id })]
    } else this.mettreNote(n)
  }

  private apresDossier(d: Dossier) {
    if (enAttente(this.file.slice(1), d.id) && this.dossiers[d.id]) this.mettreDossier({ ...d, name: this.dossiers[d.id].name, parent_id: this.dossiers[d.id].parent_id })
    else this.mettreDossier(d)
  }

  private remplacerReference(de: string, vers: string) {
    for (const n of Object.values(this.notes)) {
      if (n.content.includes(de)) this.modifierNote(n.id, { content: n.content.split(de).join(vers) })
    }
  }

  proprietaireDe(dossier: string | null): Role {
    return dossier ? (this.dossiers[dossier]?.role ?? 'owner') : 'owner'
  }

  creerNote(dossier: string | null, titre = '', contenu = ''): string {
    this.quitterVide(this.neuve)
    const id = nouvelId()
    const t = maintenant()
    const role = this.proprietaireDe(dossier) === 'read' ? 'owner' : this.proprietaireDe(dossier)
    const place = this.proprietaireDe(dossier) === 'read' ? null : dossier
    this.mettreNote({ id, folder_id: place, title: titre, content: contenu, tags: tags(contenu), links: liens(contenu), version: 0, revision: 0, updated_by: this.sub, created_at: t, updated_at: t, deleted_at: null, role })
    if (titre || contenu) this.enfiler({ op: 'creer-note', id, folder_id: place, title: titre, content: contenu })
    else this.neuve = id
    return id
  }

  private garderNeuve(id: string, attendre = 0) {
    const n = this.notes[id]
    if (!n || id !== this.neuve) return
    this.neuve = ''
    this.enfiler({ op: 'creer-note', id, folder_id: n.folder_id, title: n.title, content: n.content }, attendre)
  }

  quitterVide(id: string) {
    if (!id || id !== this.neuve) return
    this.neuve = ''
    const reste = { ...this.notes }
    delete reste[id]
    this.notes = reste
  }

  modifierNote(id: string, m: { title?: string; content?: string; folder_id?: string | null }) {
    const n = this.notes[id]
    if (!n || n.role === 'read') return
    const suivant: Note = {
      ...n,
      ...(m.title !== undefined ? { title: m.title } : {}),
      ...(m.folder_id !== undefined ? { folder_id: m.folder_id } : {}),
      ...(m.content !== undefined ? { content: m.content, tags: tags(m.content), links: liens(m.content) } : {}),
      updated_at: maintenant(),
    }
    if (suivant.title === n.title && suivant.content === n.content && suivant.folder_id === n.folder_id) return
    this.mettreNote(suivant)
    if (id === this.neuve) { this.garderNeuve(id, DELAI_ECRITURE); return }
    const base = this.refus[id]?.base ?? { title: n.title, content: n.content, folder_id: n.folder_id }
    this.enfiler({ op: 'ecrire-note', id, folder_id: suivant.folder_id, title: suivant.title, content: suivant.content, version: n.version, base }, DELAI_ECRITURE)
  }

  supprimerNote(id: string) {
    const n = this.notes[id]
    if (!n || n.role === 'read') return
    if (id === this.neuve) { this.quitterVide(id); return }
    const local = creationEnAttente(this.file, id)
    if (local) {
      const reste = { ...this.notes }
      delete reste[id]
      this.notes = reste
    } else this.mettreNote({ ...n, deleted_at: maintenant() })
    this.enfiler({ op: 'supprimer-note', id })
  }

  restaurerNote(id: string) {
    const n = this.notes[id]
    if (n?.role !== 'owner') return
    const dossierSupprime = n.folder_id && this.dossiers[n.folder_id]?.deleted_at
    this.mettreNote({ ...n, deleted_at: null, folder_id: dossierSupprime ? null : n.folder_id })
    this.enfiler({ op: 'restaurer-note', id })
  }

  creerDossier(parent: string | null, nom: string): string {
    const id = nouvelId()
    const t = maintenant()
    const role = parent ? (this.dossiers[parent]?.role ?? 'owner') : 'owner'
    this.mettreDossier({ id, parent_id: parent, name: nom, revision: 0, created_at: t, updated_at: t, deleted_at: null, role })
    this.enfiler({ op: 'creer-dossier', id, parent_id: parent, name: nom })
    return id
  }

  renommerDossier(id: string, nom: string) {
    const d = this.dossiers[id]
    if (!d || d.role === 'read' || !nom.trim() || nom === d.name) return
    this.mettreDossier({ ...d, name: nom.trim() })
    this.enfiler({ op: 'modifier-dossier', id, name: nom.trim() })
  }

  descendants(id: string): Set<string> {
    const vus = new Set<string>([id])
    let ajoute = true
    while (ajoute) {
      ajoute = false
      for (const d of Object.values(this.dossiers)) if (d.parent_id && vus.has(d.parent_id) && !vus.has(d.id)) { vus.add(d.id); ajoute = true }
    }
    return vus
  }

  deplacerDossier(id: string, parent: string | null): boolean {
    const d = this.dossiers[id]
    if (!d || d.role === 'read' || d.parent_id === parent) return false
    if (parent && this.descendants(id).has(parent)) return false
    this.mettreDossier({ ...d, parent_id: parent })
    this.enfiler({ op: 'modifier-dossier', id, parent_id: parent })
    return true
  }

  supprimerDossier(id: string) {
    const d = this.dossiers[id]
    if (!d || d.role === 'read') return
    const quand = maintenant()
    const arbre = this.descendants(id)
    const dossiers = { ...this.dossiers }
    for (const x of arbre) if (dossiers[x] && !dossiers[x].deleted_at) dossiers[x] = { ...dossiers[x], deleted_at: quand }
    const notes = { ...this.notes }
    for (const n of Object.values(notes)) if (n.folder_id && arbre.has(n.folder_id) && !n.deleted_at) notes[n.id] = { ...n, deleted_at: quand }
    this.dossiers = dossiers
    this.notes = notes
    this.enfiler({ op: 'supprimer-dossier', id })
  }

  restaurerDossier(id: string) {
    const d = this.dossiers[id]
    if (!d?.deleted_at || d.role !== 'owner') return
    const quand = d.deleted_at
    const arbre = this.descendants(id)
    const dossiers = { ...this.dossiers }
    for (const x of arbre) if (dossiers[x]?.deleted_at === quand) dossiers[x] = { ...dossiers[x], deleted_at: null }
    if (d.parent_id && dossiers[d.parent_id]?.deleted_at) dossiers[id] = { ...dossiers[id], parent_id: null }
    const notes = { ...this.notes }
    for (const n of Object.values(notes)) if (n.folder_id && arbre.has(n.folder_id) && n.deleted_at === quand) notes[n.id] = { ...n, deleted_at: null }
    this.dossiers = dossiers
    this.notes = notes
    this.enfiler({ op: 'restaurer-dossier', id })
  }

  async viderCorbeille(): Promise<boolean> {
    try {
      await this.envoyer()
      await this.api.viderCorbeille()
    } catch (e) {
      this.erreur = horsLigne(e) ? 'Vider la corbeille demande une connexion.' : message(e)
      return false
    }
    const notes = { ...this.notes }
    for (const n of Object.values(notes)) if (n.deleted_at && n.role === 'owner') delete notes[n.id]
    const dossiers = { ...this.dossiers }
    for (const d of Object.values(dossiers)) if (d.deleted_at && d.role === 'owner') delete dossiers[d.id]
    this.notes = notes
    this.dossiers = dossiers
    this.sauvegarder()
    return true
  }

  async joindre(note: string, fichier: Blob, nom: string, refus = ''): Promise<string> {
    const local = nouvelId()
    this.garderNeuve(note)
    if (refus) {
      this.refuserFichier({ op: 'joindre', id: note, local, nom, type: fichier.type }, refus, false)
      return `${LOCAL}${local}`
    }
    await this.depot?.garderImage(local, fichier)
    this.enfiler({ op: 'joindre', id: note, local, nom, type: fichier.type })
    return `${LOCAL}${local}`
  }

  async fichier(src: string): Promise<Blob | null> {
    const local = src.startsWith(LOCAL) ? src.slice(LOCAL.length) : null
    const id = src.startsWith(FICHIER) ? src.slice(FICHIER.length) : null
    if (!local && !id) return null
    const cache = await this.depot?.image((local ?? id)!)
    if (cache || !id) return cache ?? null
    try {
      const b = await this.api.fichier(id)
      await this.depot?.garderImage(id, b)
      return b
    } catch { return null }
  }

  image(src: string): Promise<string | null> {
    const deja = this.images.get(src)
    if (deja) return deja
    const p = this.fichier(src).then((b) => (b ? URL.createObjectURL(b) : null))
    this.images.set(src, p)
    void p.then((u) => { if (!u) this.images.delete(src) })
    return p
  }

  async chercher(q: string, tag?: string): Promise<{ resultats: Resultat[]; local: boolean }> {
    if (!q.trim() && !tag) return { resultats: [], local: false }
    const locaux = chercherLocalement(this.liste, q, tag)
    if (this.reseau !== 'hors-ligne') {
      try {
        const vus = new Set(locaux.map((x) => x.id))
        const r = await this.api.chercher(q, tag)
        return { resultats: [...locaux, ...r.results.filter((x) => !vus.has(x.id)).map((x) => ({ ...x, snippet: epurer(x.snippet) }))], local: false }
      } catch (e) { if (!horsLigne(e)) throw e }
    }
    return { resultats: locaux, local: true }
  }

  async chargerPartages() {
    try {
      this.partages = await this.api.partages()
      this.erreurPartages = ''
    } catch (e) { this.erreurPartages = horsLigne(e) ? 'Les partages demandent une connexion.' : message(e) }
  }

  async partager(kind: Genre, cible: string, qui: Cible, role: 'read' | 'write'): Promise<{ erreur?: string; compte?: string | null }> {
    try {
      this.garderNeuve(cible)
      await this.envoyer()
      const p = await this.api.partager({ kind, target_id: cible, ...qui, role })
      await this.chargerPartages()
      return { compte: p.account }
    } catch (e) { return { erreur: e instanceof ApiError && e.code === 'aegis_unavailable' ? e.message : horsLigne(e) ? 'Partager demande une connexion.' : message(e) } }
  }

  async retirerPartage(id: string): Promise<string | null> {
    try {
      await this.api.retirerPartage(id)
      await this.chargerPartages()
      await this.synchroniser()
      return null
    } catch (e) { return horsLigne(e) ? 'Retirer un partage demande une connexion.' : message(e) }
  }

  recu(genre: Genre, id: string): PartageRecu | undefined {
    const recus = this.partages?.received ?? []
    const direct = recus.find((p) => p.kind === genre && p.target_id === id)
    if (direct) return direct
    const parent = genre === 'note' ? this.notes[id]?.folder_id : this.dossiers[id]?.parent_id
    return parent ? this.recu('folder', parent) : undefined
  }

  donnes(genre: Genre, id: string): PartageDonne[] {
    return (this.partages?.given ?? []).filter((p) => p.kind === genre && p.target_id === id)
  }

  oublierConflit(de: string) { this.conflits = this.conflits.filter((c) => c.de !== de) }

  sousDossiers(parent: string | null): Dossier[] {
    return Object.values(this.dossiers).filter((d) => !d.deleted_at && d.parent_id === parent && (parent !== null || d.role === 'owner')).sort(parNom)
  }

  notesDe(dossier: string | null): Note[] {
    return this.liste.filter((n) => !n.deleted_at && n.folder_id === dossier && (dossier !== null || n.role === 'owner')).sort(parDate)
  }

  partagesRecus = $derived.by(() => ({
    dossiers: Object.values(this.dossiers).filter((d) => !d.deleted_at && d.role !== 'owner' && (!d.parent_id || !this.dossiers[d.parent_id])).sort(parNom),
    notes: this.liste.filter((n) => !n.deleted_at && n.role !== 'owner' && (!n.folder_id || !this.dossiers[n.folder_id])).sort(parDate),
  }))

  corbeille = $derived.by(() => ({
    dossiers: Object.values(this.dossiers).filter((d) => d.deleted_at && d.role === 'owner' && !(d.parent_id && this.dossiers[d.parent_id]?.deleted_at === d.deleted_at)).sort(parNom),
    notes: this.liste.filter((n) => n.deleted_at && n.role === 'owner' && !(n.folder_id && this.dossiers[n.folder_id]?.deleted_at === n.deleted_at)).sort(parDate),
  }))

  tags = $derived.by(() => {
    const c = new Map<string, number>()
    for (const n of this.liste) if (!n.deleted_at) for (const t of n.tags) c.set(t, (c.get(t) ?? 0) + 1)
    return [...c.entries()].map(([tag, nombre]) => ({ tag, nombre })).sort((a, b) => a.tag.localeCompare(b.tag, 'fr'))
  })

  recentes = $derived(this.liste.filter((n) => !n.deleted_at).sort(parDate).slice(0, 30))

  parTitre(titre: string): Note | undefined {
    const t = titre.trim().toLowerCase()
    return this.liste.filter((n) => !n.deleted_at && n.title.trim().toLowerCase() === t).sort(parDate)[0]
  }

  retroliens(id: string): Note[] {
    const n = this.notes[id]
    if (!n) return []
    const t = n.title.trim().toLowerCase()
    return this.liste.filter((x) => x.id !== id && !x.deleted_at && x.links.includes(t)).sort(parDate)
  }

  chemin(dossier: string | null): Dossier[] {
    const c: Dossier[] = []
    let d = dossier ? this.dossiers[dossier] : undefined
    while (d && c.length < 64) {
      c.unshift(d)
      d = d.parent_id ? this.dossiers[d.parent_id] : undefined
    }
    return c
  }
}

export const griffon = new EtatGriffon(griffonApi, { appareil: () => platform.label() })
