import { pelliculeApi, message, type Album, type Avancement, type AlbumDetail, type Filtre, type Lieu, type Media, type Modification, type Mois, type PersonneVue, type Recherche } from './api'
import { collerSur } from './editeur/atelier'
import type { Reglages } from './editeur/modele'
import { ApiError } from '../../socle/http'
import { notify } from '../../socle/lib/ui'
import { envoyer, typeDe, type Suivi } from './envoi'
import { avant, moisDe } from './vues'

interface Liste { media: Media[]; next: string | null; charge: boolean; enCours: boolean; erreur: string }
export interface Import { cle: number; nom: string; taille: number; suivi: Suivi; fichier: File; album?: Album }

const vide = (): Liste => ({ media: [], next: null, charge: false, enCours: false, erreur: '' })
const FILTRES: Filtre[] = ['all', 'favorites', 'archive', 'trash']

const IMPORT_COUPE = 'estompe.pellicule.import'
const VERROU_IMPORT = 'pellicule-import'
const EN_ROUTE: Suivi['etat'][] = ['attente', 'empreinte', 'envoi']
const retenir = (e: BeforeUnloadEvent) => e.preventDefault()

export const appartient = (m: Media, f: Filtre) =>
  f === 'trash' ? !!m.deleted_at : !m.deleted_at && (f === 'favorites' ? m.favorite : f === 'archive' ? m.archived : !m.archived)

class Pellicule {
  listes = $state<Record<Filtre, Liste>>({ all: vide(), favorites: vide(), archive: vide(), trash: vide() })
  albums = $state<Album[] | null>(null)
  album = $state<AlbumDetail | null>(null)
  erreurAlbum = $state('')
  albumAbsent = $state(false)
  erreurAlbums = $state('')
  imports = $state<Import[]>([])
  resultats = $state<Liste & { cle: string }>({ ...vide(), cle: '' })
  frise = $state<Mois[] | null>(null)
  souvenirs = $state<Media[]>([])
  lieux = $state<Lieu[] | null>(null)
  erreurLieux = $state('')
  personnes = $state<PersonneVue[] | null>(null)
  personnesCachees = $state<PersonneVue[] | null>(null)
  traitement = $state<Avancement | null>(null)
  private suivi: ReturnType<typeof setTimeout> | undefined
  erreurPersonnes = $state('')
  erreurCachees = $state('')
  retoucheCopiee = $state.raw<Reglages | null>(null)
  moi = ''
  importInterrompu = $state(0)
  fenetreImport = false
  private cle = 0
  private file: Promise<void> = Promise.resolve()

  reinitialiser() {
    for (const f of FILTRES) this.listes[f] = vide()
    this.albums = null
    this.album = null
    this.imports = []
    this.resultats = { ...vide(), cle: '' }
    this.frise = null
    this.souvenirs = []
    this.lieux = null
    this.personnes = null
    this.retoucheCopiee = null
  }

  async suivreTraitement() {
    clearTimeout(this.suivi)
    const avant = this.traitement?.remaining
    try { this.traitement = await pelliculeApi.avancement() } catch { this.traitement = null; return }
    const n = this.traitement.remaining
    if (avant !== undefined && n < avant) {
      const enCours = [...new Set(Object.values(this.listes).flatMap((l) => l.media).concat(this.album?.media ?? []).filter((m) => m.state === 'processing').map((m) => m.id))].slice(0, 40)
      for (const id of enCours) { try { const m = await pelliculeApi.lire(id); if (m.state === 'ready') this.placer(m) } catch {} }
    }
    if (n > 0) this.suivi = setTimeout(() => void this.suivreTraitement(), 10_000)
  }

  arreterSuivi() { clearTimeout(this.suivi) }

  async chercher(r: Recherche, suite = false) {
    const cle = JSON.stringify(r)
    if (this.resultats.cle !== cle) this.resultats = { ...vide(), cle }
    const l = this.resultats
    if (l.enCours || (suite && (!l.charge || !l.next))) return
    l.enCours = true
    l.erreur = ''
    try {
      const p = await pelliculeApi.lister('all', suite ? l.next : null, 200, r)
      if (this.resultats !== l) return
      l.media = suite ? [...l.media, ...p.media.filter((m) => !l.media.some((x) => x.id === m.id))] : p.media
      l.next = p.next
      l.charge = true
    } catch (e) {
      l.erreur = message(e, 'La recherche a échoué.')
    } finally {
      l.enCours = false
    }
  }

  async chargerAccueil() {
    const [f, s] = await Promise.allSettled([pelliculeApi.frise(), pelliculeApi.souvenirs()])
    if (f.status === 'fulfilled') this.frise = f.value.months
    if (s.status === 'fulfilled') this.souvenirs = s.value.media
  }

  async atteindre(mois: string) {
    const l = this.listes.all
    const attendre = () => new Promise((r) => setTimeout(r, 50))
    while (!l.erreur) {
      if (l.enCours) { await attendre(); continue }
      if (!l.charge) { await this.charger('all'); continue }
      if (!l.next || (l.media.length && moisDe(l.media[l.media.length - 1]) < mois)) return
      await this.charger('all', true)
    }
  }

  async chargerLieux() {
    this.erreurLieux = ''
    try { this.lieux = (await pelliculeApi.lieux()).places } catch (e) { this.erreurLieux = message(e, 'Impossible de charger les lieux.') }
  }

  async chargerPersonnes() {
    this.erreurPersonnes = ''
    try { this.personnes = (await pelliculeApi.personnes()).people } catch (e) { this.erreurPersonnes = message(e, 'Impossible de charger les personnes.') }
  }

  async renommerPersonne(p: PersonneVue, nom: string | null) {
    const r = await pelliculeApi.renommerPersonne(p.id, nom)
    p.name = r.name
  }

  async chargerCachees() {
    this.erreurCachees = ''
    try { this.personnesCachees = (await pelliculeApi.personnes(true)).people } catch (e) { this.erreurCachees = message(e, 'Impossible de charger les personnes ignorées.') }
  }

  async masquer(p: PersonneVue, oui: boolean) {
    await pelliculeApi.masquerPersonne(p.id, oui)
    if (oui) {
      this.personnes = (this.personnes ?? []).filter((x) => x.id !== p.id)
      if (this.personnesCachees) this.personnesCachees = [{ ...p, hidden: true }, ...this.personnesCachees]
    } else {
      this.personnesCachees = (this.personnesCachees ?? []).filter((x) => x.id !== p.id)
      void this.chargerPersonnes()
    }
  }

  async reunir(liste: PersonneVue[]) {
    const [garde, ...autres] = [...liste].sort((a, b) => Number(!a.name) - Number(!b.name) || b.count - a.count)
    for (const p of autres) await this.fusionnerPersonne(p, garde)
    return garde
  }

  async fusionnerPersonne(p: PersonneVue, dans: PersonneVue) {
    await pelliculeApi.fusionnerPersonne(p.id, dans.id)
    dans.count += p.count
    this.personnes = (this.personnes ?? []).filter((x) => x.id !== p.id)
  }

  async charger(f: Filtre, suite = false) {
    const l = this.listes[f]
    if (l.enCours || (suite && (!l.charge || !l.next))) return
    l.enCours = true
    l.erreur = ''
    try {
      const p = await pelliculeApi.lister(f, suite ? l.next : null)
      l.media = suite ? [...l.media, ...p.media.filter((m) => !l.media.some((x) => x.id === m.id))] : p.media
      l.next = p.next
      l.charge = true
    } catch (e) {
      l.erreur = message(e, 'Impossible de charger les photos.')
    } finally {
      l.enCours = false
    }
  }

  placer(m: Media) {
    const a = this.album?.media
    const k = a?.findIndex((x) => x.id === m.id) ?? -1
    if (a && k >= 0) { if (m.deleted_at) a.splice(k, 1); else a[k] = m }
    for (const r of [this.resultats.media, this.souvenirs]) {
      const n = r.findIndex((x) => x.id === m.id)
      if (n >= 0) { if (m.deleted_at) r.splice(n, 1); else r[n] = m }
    }
    for (const f of FILTRES) {
      const l = this.listes[f]
      const i = l.media.findIndex((x) => x.id === m.id)
      if (!appartient(m, f)) { if (i >= 0) l.media.splice(i, 1); continue }
      if (i >= 0) { l.media[i] = m; continue }
      if (!l.charge) continue
      const j = l.media.findIndex((x) => avant(m, x) < 0)
      if (j < 0 && l.next) continue
      l.media.splice(j < 0 ? l.media.length : j, 0, m)
    }
  }

  async modifier(m: Media, mod: Modification) {
    this.placer({ ...m, ...mod } as Media)
    try { this.placer(await pelliculeApi.modifier(m.id, mod)) } catch (e) { this.placer(m); throw new Error(message(e, 'La modification a échoué.')) }
  }

  private nommer(medias: Media[], un: string, plusieurs: string) {
    const quoi = medias.length > 1 ? `${medias.length} éléments` : medias[0]?.kind === 'video' ? 'Vidéo' : 'Photo'
    return `${quoi} ${medias.length > 1 ? plusieurs : un}.`
  }

  async archiver(medias: Media[], archived: boolean) {
    for (const m of medias) await this.modifier(m, { archived })
    const retour = async () => { for (const m of medias) await this.modifier({ ...m, archived }, { archived: !archived }) }
    notify.annulable(archived ? this.nommer(medias, 'archivée', 'archivés') : this.nommer(medias, 'remise dans Photos', 'remis dans Photos'), retour)
  }

  async jeter(medias: Media[]) {
    await this.supprimer(medias)
    notify.annulable(this.nommer(medias, 'à la corbeille', 'à la corbeille'), () => this.reprendre(medias))
  }

  async recuperer(medias: Media[]) {
    await this.reprendre(medias)
    notify.ok(this.nommer(medias, 'restaurée', 'restaurés'))
  }

  async collerRetouche(medias: Media[]) {
    const reglages = this.retoucheCopiee
    if (!reglages) return 0
    const photos = medias.filter((m) => m.kind === 'photo' && (m.preview || m.thumbnail))
    for (const m of photos) this.placer(await collerSur(m, reglages).catch((e) => { throw new Error(message(e, `La retouche n’a pas pu être collée sur ${m.name}.`)) }))
    return photos.length
  }

  async supprimer(medias: Media[]) {
    const maintenant = new Date().toISOString()
    for (const m of medias) {
      await pelliculeApi.supprimer(m.id).catch((e) => { throw new Error(message(e, 'La suppression a échoué.')) })
      this.placer({ ...m, deleted_at: maintenant })
    }
  }

  private async reprendre(medias: Media[]) {
    for (const m of medias) this.placer(await pelliculeApi.restaurer(m.id).catch((e) => { throw new Error(message(e, 'La restauration a échoué.')) }))
  }

  async effacer(medias: Media[]) {
    for (const m of medias) {
      await pelliculeApi.supprimer(m.id).catch((e) => { throw new Error(message(e, 'La suppression a échoué.')) })
      const t = this.listes.trash.media
      const i = t.findIndex((x) => x.id === m.id)
      if (i >= 0) t.splice(i, 1)
    }
  }

  async viderCorbeille() {
    await pelliculeApi.viderCorbeille()
    this.listes.trash = { ...vide(), charge: true }
  }

  async chargerAlbums() {
    this.erreurAlbums = ''
    try { this.albums = await pelliculeApi.albums() } catch (e) { this.erreurAlbums = message(e, 'Impossible de charger les albums.') }
  }

  async creerAlbum(nom: string) {
    const a = await pelliculeApi.creerAlbum(nom)
    this.albums = [a, ...(this.albums ?? [])]
    return a
  }

  async chargerAlbum(id: string) {
    if (this.album?.album.id !== id) this.album = null
    this.erreurAlbum = ''
    this.albumAbsent = false
    try { this.album = await pelliculeApi.album(id) } catch (e) {
      if (e instanceof ApiError && (e.status === 404 || e.status === 403)) this.albumAbsent = true
      else this.erreurAlbum = message(e, 'Impossible d’ouvrir cet album.')
    }
  }

  async retirerDeAlbum(medias: Media[]) {
    const d = this.album
    if (!d) return
    for (const m of medias) {
      await pelliculeApi.retirerDeAlbum(d.album.id, m.id).catch((e) => { throw new Error(message(e, 'Impossible de retirer de l’album.')) })
      d.media = d.media.filter((x) => x.id !== m.id)
    }
    d.album.count = d.media.length
  }

  async ajouterAuAlbum(album: Album, medias: Media[]) {
    const r = await pelliculeApi.ajouterAuAlbum(album.id, medias.map((m) => m.id))
    void this.chargerAlbums()
    if (this.album?.album.id === album.id) void this.chargerAlbum(album.id)
    return r.added
  }

  aMoi(m: Media) { return m.owner === this.moi }

  private async rangerDansAlbum(album: Album, m: Media) {
    await pelliculeApi.ajouterAuAlbum(album.id, [m.id]).catch((e) => { throw new Error(`Arrivée dans Photos, mais pas dans « ${album.name} » : ${message(e, 'l’ajout a échoué.')}`) })
    const d = this.album
    if (d?.album.id !== album.id || d.media.some((x) => x.id === m.id)) return
    const j = d.media.findIndex((x) => avant(m, x) < 0)
    d.media.splice(j < 0 ? d.media.length : j, 0, m)
    d.album.count++
  }

  private suivreImport() {
    const reste = this.imports.filter((i) => EN_ROUTE.includes(i.suivi.etat)).length
    const cle = `${IMPORT_COUPE}.${this.moi}`
    try { if (reste) localStorage.setItem(cle, String(reste)); else localStorage.removeItem(cle) } catch {}
    if (reste) { addEventListener('beforeunload', retenir); return }
    removeEventListener('beforeunload', retenir)
    if (this.fenetreImport || !this.imports.length) return
    const arrives = this.imports.filter((i) => i.suivi.etat === 'fini').length
    if (arrives) notify.ok(`${arrives > 1 ? `${arrives} photos ajoutées` : '1 photo ajoutée'} à Pellicule.`)
    this.nettoyerImports()
  }

  async verifierImportInterrompu() {
    const n = Number(localStorage.getItem(`${IMPORT_COUPE}.${this.moi}`))
    if (!n || this.importEnCours) return
    const verrous = await navigator.locks?.query()
    if (!verrous?.held?.some((v) => v.name === VERROU_IMPORT)) this.importInterrompu = n
  }

  oublierImportInterrompu() {
    this.importInterrompu = 0
    localStorage.removeItem(`${IMPORT_COUPE}.${this.moi}`)
  }

  importer(fichiers: File[], album?: Album) {
    const nouveaux: Import[] = fichiers.filter((f) => typeDe(f.name, f.type)).map((f) => ({ cle: ++this.cle, nom: f.name, taille: f.size, suivi: { etat: 'attente', fait: 0, total: f.size }, fichier: f, album }))
    this.imports = [...this.imports, ...nouveaux]
    this.importInterrompu = 0
    this.suivreImport()
    nouveaux.forEach((n) => {
      this.file = this.file.then(async () => {
        const ligne = () => this.imports.find((x) => x.cle === n.cle)
        try {
          let dernier: Suivi | undefined
          const suivre = (s: Suivi) => { const l = ligne(); if (l) l.suivi = s }
          const r = await envoyer(n.fichier, (s) => { if (EN_ROUTE.includes(s.etat)) suivre(s); else dernier = s })
          this.placer(r.media)
          if (album) await this.rangerDansAlbum(album, r.media)
          if (dernier) suivre(dernier)
        } catch (e) {
          const l = ligne()
          if (l) l.suivi = { ...l.suivi, etat: 'erreur', erreur: message(e, e instanceof Error ? e.message : 'L’envoi a échoué.') }
        }
        this.suivreImport()
      })
    })
    if (nouveaux.length) void navigator.locks?.request(VERROU_IMPORT, () => this.file)
    if (album && nouveaux.length) this.file = this.file.then(() => this.chargerAlbums())
    return fichiers.length - nouveaux.length
  }

  get importEnCours() { return this.imports.some((i) => EN_ROUTE.includes(i.suivi.etat)) }

  nettoyerImports() { this.imports = this.imports.filter((i) => i.suivi.etat !== 'fini' && i.suivi.etat !== 'present') }

  oublierImports() { this.imports = this.imports.filter((i) => EN_ROUTE.includes(i.suivi.etat)) }

  reessayer() {
    const rates = this.imports.filter((i) => i.suivi.etat === 'erreur')
    this.imports = this.imports.filter((i) => i.suivi.etat !== 'erreur')
    for (const album of new Set(rates.map((i) => i.album))) this.importer(rates.filter((i) => i.album === album).map((i) => i.fichier), album)
  }
}

export const pellicule = new Pellicule()
