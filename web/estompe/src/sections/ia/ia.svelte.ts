import type { Places } from '../../lib/place.svelte'
import { confirmer } from '@plbls/ui-svelte'
import { platform } from '../../lib/platform'
import { REFLEXION_MAX, aResumer, appelEcrit, consigneBase, messagesResume, repetition, FORMATS, FORMATS_VIDEO, INDEX_VIDE, familleVideo, imagesVideo, roleVideo, type FamilleVideo, type RoleVideo, type Telechargement, cheminsParties, corpsEchantillonnage, reglagesModele, type Publication, type ReglagesModele, RECHERCHES_MAX, avecImages, outilImage, outilVideo, outilWeb, type VideoMessage, appelDansTexte, lireRequeteWeb, estModeleSvg, messagesSvg, VERROUILLAGE_MS, dimensionsSource, familleImage, lireAppel, lireOutil, messagesOpenAi, nouvelId, resumer, roleImage, sourcesConversation, type Action, type Composant, type Conversation, type Morceau, type Etat, type FichierHf, type Genre, type ImageMessage, type Index, type Message, type Modele, type Outils, type RechercheWeb, type ResultatWeb, type RoleImage, type Stats, type Brouillon, type Mode, type ChoixStrata, type GenreProduction } from './ia'

export interface Travail { id: string; libelle: string; recu: number; total: number | null; erreur?: string }
export interface LoraActive { fichier: string; poids: number }
export interface ReglagesAction { modele: string; etapes: number; guidage: number; loras: LoraActive[] }
export interface ReglagesImage { creation: ReglagesAction; retouche: ReglagesAction; negatif: string; format: number; graine: number; echantillonneur: string; planificateur: string; force: number }
export interface ReglagesVideoActifs { modele: string; format: number; duree: number; ips: number; etapes: number; guidage: number; decalage: number; graine: number; negatif: string }
export interface VideoEnCours { id: string; invite: string; part: number; etape: string; conv?: string }
interface DemandeImage { edition: boolean; loras: LoraActive[]; modele: string; vae: string; encodeur: string; vision: string; invite: string; negatif: string; largeur: number; hauteur: number; etapes: number; guidage: number; graine: number; echantillonneur: string; planificateur: string; sources: string[]; force: number }

const tailleImage = async (url: string) => {
  const img = new Image()
  img.src = url
  await img.decode()
  return dimensionsSource(img.naturalWidth, img.naturalHeight)
}

const pilote = () => {
  const d = platform.ia
  if (!d) throw new Error('IA locale indisponible sur cette plateforme')
  return d
}

export const appeler = <T = void>(cmd: string, args?: Record<string, unknown>) => pilote().invoke<T>(cmd, args)

export const texteErreur = (e: unknown) => (e instanceof Error ? e.message : String(e))

const vuesVides = () => ({ filtre: 'tout' as GenreProduction | 'tout', recherche: '', genre: 'texte' as Genre, modele: '', mode: 'discuter' as Mode })

class EspaceIa {
  etat = $state<Etat | null>(null)
  index = $state<Index>(INDEX_VIDE)
  modeles = $state<Modele[]>([])
  travaux = $state<Travail[]>([])
  erreur = $state('')
  enCours = $state<Record<string, { conv: Conversation; requete: string }>>({})
  stats = $state<{ modele: string; valeurs: Stats } | null>(null)
  generation = $state<{ id: string; invite: string; part: number; action: Action; conv?: string } | null>(null)
  reglages = $state<ReglagesImage>({ creation: { modele: '', etapes: 20, guidage: 7, loras: [] }, retouche: { modele: '', etapes: 20, guidage: 7, loras: [] }, negatif: '', format: 0, graine: -1, echantillonneur: '', planificateur: '', force: 0.6 })
  video = $state<VideoEnCours | null>(null)
  brouillon = $state<Brouillon | null>(null)
  strata = $state<ChoixStrata[]>([])
  journalStrata = $state<{ id: string; lignes: string[] } | null>(null)
  reglagesVideo = $state<ReglagesVideoActifs>({ modele: '', format: 2, duree: 5, ips: 24, etapes: 20, guidage: 5, decalage: 5, graine: -1, negatif: '' })
  vues = $state(vuesVides())
  readonly places: Places = new Map()
  readonly auVerrouillage = new Set<() => void>()
  private annulees = new Set<string>()
  private webAutorise = false
  private minuterie: ReturnType<typeof setTimeout> | undefined

  prendreBrouillon(mode: Mode): Brouillon | null {
    const b = this.brouillon
    if (b?.mode !== mode) return null
    this.brouillon = null
    return b
  }

  get ouvert() { return !!this.etat?.deverrouille }

  async actualiser() {
    this.etat = await appeler<Etat>('ia_etat')
    if (this.etat.deverrouille) await this.charger()
  }

  private async charger() {
    const brut = await pilote().invoke<ArrayBuffer>('ia_lire', { nom: 'index' })
    this.index = brut.byteLength ? { ...INDEX_VIDE, ...JSON.parse(new TextDecoder().decode(brut)) } : { ...INDEX_VIDE }
    await this.chargerModeles()
    if (!this.reglages.creation.modele) this.choisirModeleImage('creation', this.index.modeleImages)
    if (!this.reglages.retouche.modele) this.choisirModeleImage('retouche', this.index.modeleRetouche)
    if (!this.reglagesVideo.modele) this.choisirModeleVideo(this.index.modeleVideos ?? this.modelesVideo('modele')[0]?.fichier ?? '')
    this.activite()
  }

  modelesImages(role: RoleImage) {
    return this.modeles.filter((m) => m.genre === 'images' && roleImage(m.fichier) === role)
  }

  get videosPretes() {
    const f = familleVideo(this.modeleVideoActif)
    return !!this.etat?.images.installe && !!f && this.composantsVideo(this.modeleVideoActif).every((c) => c.fichier)
  }

  get imagesPretes() {
    return !!this.etat?.images.installe && this.modelesImages('modele').length > 0
  }

  modelesPour(action: Action) {
    const liste = this.modelesImages('modele')
    return action === 'creation' ? liste.filter((m) => !familleImage(m.fichier).retouche) : [...liste].sort((a, b) => Number(familleImage(b.fichier).retouche) - Number(familleImage(a.fichier).retouche))
  }

  modeleActif(action: Action) {
    const liste = this.modelesPour(action)
    return liste.find((m) => m.fichier === this.reglages[action].modele)?.fichier ?? liste[0]?.fichier ?? ''
  }

  choisirModeleImage(action: Action, fichier: string) {
    Object.assign(this.reglages[action], { modele: fichier, ...familleImage(fichier).reglages })
  }

  composants(fichier: string) {
    return familleImage(fichier).composants.map((c) => ({ ...c, fichier: this.modelesImages(c.role).find((m) => c.motif.test(m.fichier))?.fichier ?? '' }))
  }

  private demandeImage(action: Action, invite: string, negatif: string, sources: string[], dimensions: { largeur: number; hauteur: number }): DemandeImage {
    const r = this.reglages
    const modele = this.modeleActif(action)
    if (!modele) throw new Error(action === 'creation' ? 'Aucun modèle de création d’images : ajoute-en un depuis la page Modèles.' : 'Aucun modèle d’images pour la retouche : ajoute-en un depuis la page Modèles.')
    const composants = this.composants(modele)
    const manquants = composants.filter((c) => !c.fichier)
    if (manquants.length) throw new Error(`${familleImage(modele).nom} a besoin de : ${manquants.map((c) => c.telechargement.libelle).join(', ')}. Télécharge-les depuis la page Images.`)
    const fichier = (role: Composant) => composants.find((c) => c.role === role)?.fichier ?? ''
    const reglage = modele === r[action].modele ? r[action] : { ...r[action], ...familleImage(modele).reglages }
    const force = familleImage(modele).retouche ? 1 : r.force
    const loras = r[action].loras.filter((l) => this.modeles.some((m) => m.genre === 'loras' && m.fichier === l.fichier))
    return { edition: familleImage(modele).retouche, loras, modele, vae: fichier('vae'), encodeur: fichier('encodeur'), vision: fichier('vision'), invite, negatif: negatif || r.negatif, ...dimensions, etapes: reglage.etapes, guidage: reglage.guidage, graine: r.graine, echantillonneur: r.echantillonneur, planificateur: r.planificateur, sources, force }
  }

  async creerImage(invite: string, sources: string[] = [], negatif = '', conv?: string): Promise<ImageMessage> {
    const dimensions = sources.length ? await tailleImage(sources[0]) : FORMATS[this.reglages.format]
    const action: Action = sources.length ? 'retouche' : 'creation'
    const nom = await this.generer(action, this.demandeImage(action, invite, negatif, sources, dimensions), conv)
    return { nom, invite }
  }

  async dataUrlImage(nom: string): Promise<string> {
    const brut = await pilote().invoke<ArrayBuffer>('ia_lire', { nom })
    return new Promise((ok, ko) => {
      const lecteur = new FileReader()
      lecteur.onload = () => ok(String(lecteur.result))
      lecteur.onerror = () => ko(lecteur.error)
      lecteur.readAsDataURL(new Blob([brut], { type: 'image/png' }))
    })
  }

  async chargerModeles() {
    this.modeles = await appeler<Modele[]>('ia_modeles')
  }

  async ouvrir(pin: string, creation: boolean) {
    await appeler(creation ? 'ia_creer' : 'ia_deverrouiller', { pin })
    await this.actualiser()
  }

  async verrouiller() {
    clearTimeout(this.minuterie)
    this.webAutorise = false
    this.index = { ...INDEX_VIDE }
    this.modeles = []
    this.vues = vuesVides()
    this.places.clear()
    for (const vider of this.auVerrouillage) vider()
    await appeler('ia_verrouiller')
    await this.actualiser()
  }

  async effacer() {
    await appeler('ia_effacer')
    this.vues = vuesVides()
    this.places.clear()
    this.index = { ...INDEX_VIDE }
    await this.actualiser()
  }

  activite() {
    clearTimeout(this.minuterie)
    if (this.ouvert) this.minuterie = setTimeout(() => void this.verrouiller(), VERROUILLAGE_MS)
  }

  async enregistrerIndex(index: Index) {
    this.index = index
    await appeler('ia_ecrire', { nom: 'index', texte: JSON.stringify(index) })
  }

  async lireConversation(id: string): Promise<Conversation | null> {
    const brut = await pilote().invoke<ArrayBuffer>('ia_lire', { nom: `conv-${id}` })
    return brut.byteLength ? JSON.parse(new TextDecoder().decode(brut)) : null
  }

  async enregistrerConversation(c: Conversation) {
    await appeler('ia_ecrire', { nom: `conv-${c.id}`, texte: JSON.stringify(c) })
    await this.enregistrerIndex(resumer(this.index, c))
  }

  async supprimerConversation(id: string) {
    this.arreterConversation(id)
    delete this.enCours[id]
    await appeler('ia_supprimer', { nom: `conv-${id}` })
    await this.enregistrerIndex({ ...this.index, conversations: this.index.conversations.filter((c) => c.id !== id) })
  }

  async urlImage(nom: string): Promise<string> {
    const brut = await pilote().invoke<ArrayBuffer>('ia_lire', { nom })
    return URL.createObjectURL(new Blob([brut], { type: 'image/png' }))
  }

  async supprimerImage(nom: string) {
    await appeler('ia_supprimer', { nom })
    await this.enregistrerIndex({ ...this.index, images: this.index.images.filter((i) => i.nom !== nom) })
  }

  private async suivre<T>(id: string, libelle: string, cmd: string, args: Record<string, unknown>): Promise<T> {
    const travail: Travail = { id, libelle, recu: 0, total: null }
    this.travaux = [...this.travaux, travail]
    const maj = (t: Partial<Travail>) => (this.travaux = this.travaux.map((x) => (x.id === id ? { ...x, ...t } : x)))
    try {
      const canal = await pilote().canal<{ recu: number; total: number | null }>((a) => maj(a))
      return await appeler<T>(cmd, { ...args, canal })
    } finally {
      this.travaux = this.travaux.filter((x) => x.id !== id)
    }
  }

  annuler(id: string) {
    this.annulees.add(id)
    void appeler('ia_annuler', { id })
  }

  arreterConversation(id: string) {
    const vive = this.enCours[id]
    if (vive) this.annuler(vive.requete)
    if (this.generation?.conv === id) this.annuler(this.generation.id)
  }

  async installerMoteur(genre: Genre) {
    await this.suivre(`moteur-${genre}`, genre === 'texte' ? 'Moteur de texte (llama.cpp)' : 'Moteur d’images et de vidéos (stable-diffusion.cpp)', 'ia_moteur_installer', { genre })
    await this.actualiser()
  }

  async installerStrata() {
    await this.suivre('moteur-strata', 'Strata', 'ia_strata_installer', {})
    await this.actualiser()
    await this.chargerStrata()
  }

  async chargerStrata() {
    this.strata = this.etat?.strata?.installe ? await appeler<ChoixStrata[]>('ia_strata_modeles') : []
  }

  async actualiserStrata() {
    await appeler('ia_strata_catalogue')
    await this.chargerStrata()
  }

  async preparerStrata(id: string) {
    this.journalStrata = { id, lignes: [] }
    const canal = await pilote().canal<string>((l) => {
      if (this.journalStrata?.id === id) this.journalStrata.lignes = [...this.journalStrata.lignes.slice(-199), l]
    })
    try {
      await appeler('ia_strata_preparer', { id, canal })
      this.journalStrata = null
    } catch (e) {
      if (this.journalStrata) this.journalStrata = { id: '', lignes: this.journalStrata.lignes }
      throw e
    } finally {
      await Promise.all([this.chargerModeles(), this.chargerStrata()])
    }
  }

  async arreterStrata() {
    await appeler('ia_strata_arreter')
    await this.chargerStrata()
  }

  async telecharger(genre: Genre, depot: string, f: FichierHf) {
    const chemins = cheminsParties(f.chemin, f.parties)
    try {
      for (const [i, chemin] of chemins.entries()) {
        const nom = chemin.split('/').pop() ?? chemin
        const libelle = chemins.length > 1 ? `${f.chemin.split('/').pop()} (partie ${i + 1}/${chemins.length})` : nom
        await this.suivre(`hf-${depot.replace('/', '__')}--${nom}`, libelle, 'ia_hf_telecharger', { genre, depot, chemin })
      }
    } finally {
      await this.chargerModeles()
    }
  }

  async verifierMoteur() {
    return appeler<Publication>('ia_moteur_verifier')
  }

  async mettreAJourMoteur() {
    await this.suivre('moteur-texte-maj', 'Mise à jour de llama.cpp', 'ia_moteur_mettre_a_jour', {})
    await this.actualiser()
  }

  async revenirMoteur() {
    await appeler('ia_moteur_revenir')
    await this.actualiser()
  }

  reglagesModele(fichier: string): ReglagesModele {
    return reglagesModele(this.index, fichier)
  }

  async enregistrerReglagesModele(fichier: string, r: ReglagesModele | null) {
    const tous = { ...this.index.reglagesModeles }
    if (r) tous[fichier] = r
    else delete tous[fichier]
    await this.enregistrerIndex({ ...this.index, reglagesModeles: tous })
  }

  async importer(genre: Genre) {
    const nom = await pilote().importer?.(genre)
    if (nom) await this.chargerModeles()
    return nom
  }

  async supprimerModele(m: Modele) {
    await appeler('ia_modele_supprimer', { genre: m.genre, fichier: m.fichier })
    await this.chargerModeles()
  }

  async envoyer(c: Conversation, projecteur: string | null, direct = false) {
    const requete = nouvelId()
    this.enCours[c.id] = { conv: c, requete }
    const vive = this.enCours[c.id].conv
    vive.maj = Date.now()
    const avant = $state.snapshot(vive) as Conversation
    vive.messages.push({ role: 'assistant', texte: '' })
    const reponse = vive.messages[vive.messages.length - 1]
    this.activite()
    try {
      await this.enregistrerConversation(avant)
      let permis: Outils = { creation: true, retouche: true }
      if (direct) reponse.outil = JSON.stringify({ invite: avant.messages.at(-1)?.texte ?? '' })
      else {
        await this.compacter(avant, vive, requete, projecteur)
        permis = await this.discuter(avant, requete, projecteur, reponse)
      }
      if (reponse.outil !== undefined && !this.annulees.has(requete)) await (reponse.outilNom === 'creer_video' ? this.videoDansConversation(vive, reponse) : this.imageDansConversation(vive, reponse, permis))
    } catch (e) {
      const t = texteErreur(e)
      reponse.erreur = t === 'annulé' ? 'Arrêté.' : t
    } finally {
      delete reponse.outil
      delete reponse.outilNom
      this.annulees.delete(requete)
      const garder = this.enCours[c.id]?.requete === requete
      if (garder) delete this.enCours[c.id]
      vive.maj = Date.now()
      if (reponse.vitesse) this.index = { ...this.index, vitesses: { ...this.index.vitesses, [c.modele]: reponse.vitesse } }
      if (garder && this.ouvert) await this.enregistrerConversation($state.snapshot(vive) as Conversation)
    }
  }

  private async compacter(c: Conversation, vive: Conversation, requete: string, projecteur: string | null) {
    if (estModeleSvg(c.modele) || c.socle === false) return
    const plage = aResumer(c, c.contexte ?? reglagesModele(this.index, c.modele).contexte ?? (this.stats?.modele === c.modele ? this.stats.valeurs.contexte : null), consigneBase(new Date()))
    if (!plage) return
    let texte = ''
    const canal = await pilote().canal<Morceau>((m) => {
      if (m.genre === 'texte') texte += m.texte
      this.activite()
    })
    const reglages = reglagesModele(this.index, c.modele)
    const corps = { ...corpsEchantillonnage(reglages.echantillonnage), chat_template_kwargs: { enable_thinking: false }, max_tokens: 1024, temperature: 0.3, messages: messagesResume(c, plage.debut, plage.fin) }
    await appeler('ia_discuter', { requete: { id: requete, modele: c.modele, projecteur, contexte: c.contexte ?? reglages.contexte, options: reglages.moteur, corps }, canal })
    if (this.annulees.has(requete)) throw new Error('annulé')
    texte = texte.replace(/<think>[\s\S]*?<\/think>/g, '').trim()
    if (texte) c.resume = vive.resume = { texte, jusque: plage.fin }
  }

  private async discuter(c: Conversation, requete: string, projecteur: string | null, reponse: Message): Promise<Outils> {
    const svg = estModeleSvg(c.modele)
    const socle = !svg && c.socle !== false
    const base = socle ? consigneBase(new Date()) : ''
    const vue = socle ? c : { ...c, resume: undefined }
    let boucle = false
    let reflexionCoupee = false
    let verifie = reponse.texte.length
    const envoyer = async (outils: Outils, relance?: string, sansReflexion = false) => {
      let appels = 0
      const canal = await pilote().canal<Morceau>((m) => {
        if (m.genre === 'stats') {
          this.stats = { modele: c.modele, valeurs: JSON.parse(m.texte) as Stats }
          if (this.stats.valeurs.vitesse > 0) reponse.vitesse = this.stats.valeurs.vitesse
          reponse.jetons = this.stats.valeurs.utilise
        }
        else if (m.genre === 'texte') {
          if (boucle) return
          reponse.texte += m.texte
          if (socle && reponse.texte.length - verifie >= 100) {
            verifie = reponse.texte.length
            const fin = repetition(reponse.texte)
            if (fin !== null) {
              boucle = true
              reponse.texte = `${reponse.texte.slice(0, fin).trimEnd()}\n\n*[Répétition coupée.]*`
              void appeler('ia_annuler', { id: requete })
            }
          }
        }
        else if (m.genre === 'reflexion') {
          if (reflexionCoupee) return
          reponse.reflexion = (reponse.reflexion ?? '') + m.texte
          if (socle && !sansReflexion && !reponse.texte && reponse.reflexion.length > REFLEXION_MAX) {
            reflexionCoupee = true
            void appeler('ia_annuler', { id: requete })
          }
        }
        else appels = lireOutil(reponse, m, appels)
        this.activite()
      })
      const suite = reponse.recherches?.length ? { ...vue, messages: [...vue.messages, { ...($state.snapshot(reponse) as Message), texte: '' }] } : vue
      const depart = familleVideo(this.modeleVideoActif)?.depart ?? 'aucune'
      const tools = [avecImages(outils) && outilImage(outils), outils.video && outilVideo(depart), outils.web && outilWeb(outils)].filter(Boolean)
      const reglages = reglagesModele(this.index, c.modele)
      const messages = svg ? messagesSvg(c) : messagesOpenAi(suite, outils, base)
      if (relance) {
        const der = messages.at(-1) as { role: string; content: unknown }
        if (der.role === 'user' && typeof der.content === 'string') der.content += `\n\n${relance}`
        else if (der.role === 'user' && Array.isArray(der.content)) der.content.push({ type: 'text', text: relance })
        else messages.push({ role: 'user', content: relance })
      }
      const corps = { ...corpsEchantillonnage(reglages.echantillonnage), ...(sansReflexion ? { chat_template_kwargs: { enable_thinking: false } } : {}), messages, temperature: c.temperature, ...(tools.length ? { tools } : {}) }
      await appeler('ia_discuter', { requete: { id: requete, conversation: c.id, modele: c.modele, projecteur, contexte: c.contexte ?? reglages.contexte, options: reglages.moteur, corps }, canal })
    }
    let outils = this.outilsActifs(c)
    const appel = async (relance?: string) => {
      try {
        await envoyer(outils, relance)
      } catch (e) {
        if (!(avecImages(outils) || outils.web || outils.video) || !/tool|jinja/i.test(texteErreur(e))) throw e
        outils = {}
        await envoyer(outils, relance)
      }
      if (reflexionCoupee && !this.annulees.has(requete)) {
        reponse.reflexion = `${reponse.reflexion ?? ''}\n\n[Réflexion coupée car trop longue : réponse demandée sans réflexion.]`
        await envoyer(outils, relance, true)
        reflexionCoupee = false
      }
      if (socle && reponse.outil === undefined && reponse.outilNom === undefined) {
        const noms = [avecImages(outils) && 'creer_image', outils.video && 'creer_video', outils.web && 'rechercher_web'].filter((n): n is string => !!n)
        const ecrit = appelEcrit(reponse.texte, noms)
        if (ecrit) {
          reponse.outilNom = ecrit.nom === 'creer_image' ? undefined : ecrit.nom
          reponse.outil = ecrit.arguments
          reponse.texte = ecrit.reste
        }
      }
    }
    const refus = { fait: false }
    for (let tour = 0; tour <= RECHERCHES_MAX + 1; tour++) {
      await appel()
      if (reponse.outilNom !== 'rechercher_web' || this.annulees.has(requete) || boucle) break
      const recherche = await this.rechercher(lireRequeteWeb(reponse.outil ?? ''), reponse.recherches?.length ?? 0, refus, outils.pages !== false)
      delete reponse.outil
      delete reponse.outilNom
      reponse.recherches = [...(reponse.recherches ?? []), recherche]
      if (this.annulees.has(requete)) break
      if (reponse.texte && !reponse.texte.endsWith('\n')) reponse.texte += '\n\n'
    }
    if (socle && !reponse.texte.trim() && reponse.outil === undefined && !this.annulees.has(requete) && !boucle) await appel('Ta réponse précédente était vide : réponds maintenant à ce message.')
    if (reponse.outilNom !== undefined && reponse.outilNom !== 'creer_image' && reponse.outilNom !== 'creer_video') delete reponse.outil
    if (reponse.outilNom !== 'creer_video' || !outils.video) delete reponse.outilNom
    const ecrit = avecImages(outils) && reponse.outil === undefined ? appelDansTexte(reponse.texte) : null
    if (ecrit) {
      reponse.outil = ecrit.appel
      reponse.texte = ecrit.reste
    }
    return outils
  }

  outilsActifs(c: Conversation): Outils {
    const svg = estModeleSvg(c.modele)
    const images = this.imagesPretes && !svg
    const web = !!this.etat?.outils && !svg && c.web !== false
    return { creation: images && c.outils !== false, retouche: images && c.retouche !== false, web, pages: web && c.pages !== false, video: this.videosPretes && !svg && c.video !== false }
  }

  private async rechercher(requete: string | null, faites: number, refus: { fait: boolean }, pages: boolean): Promise<RechercheWeb> {
    const echec = (texte: string): RechercheWeb => ({ requete: requete ?? '', resultats: [], echec: texte })
    if (!requete) return echec('Recherche vide : donne des mots-clés.')
    if (faites >= RECHERCHES_MAX) return echec(`Limite de ${RECHERCHES_MAX} recherches atteinte : réponds avec les résultats déjà obtenus.`)
    if (!this.webAutorise) {
      if (refus.fait || !(await confirmer({ titre: 'Autoriser la recherche sur internet ?', message: `Le modèle veut chercher « ${requete} » sur DuckDuckGo. Si tu acceptes, ses recherches quittent l’appareil sans autre question jusqu’au verrouillage de l’espace IA ou la fermeture de Plbls.`, action: 'Autoriser' }))) {
        refus.fait = true
        return echec('L’utilisateur a refusé la recherche sur internet : réponds sans, et précise que tu n’as pas pu vérifier en ligne.')
      }
      if (!this.ouvert) return echec('Espace IA verrouillé.')
      this.webAutorise = true
    }
    this.activite()
    try {
      return { requete, resultats: await appeler<ResultatWeb[]>('ia_web_chercher', { texte: requete, pages }) }
    } catch (e) {
      return echec(`La recherche a échoué : ${texteErreur(e)}`)
    }
  }

  private async videoDansConversation(vive: Conversation, reponse: Message) {
    const appel = lireAppel(reponse.outil ?? '')
    delete reponse.outil
    if (!appel) throw new Error('Décris la vidéo à créer.')
    const depart = familleVideo(this.modeleVideoActif)?.depart ?? 'aucune'
    const { pieces, noms } = depart === 'aucune' ? { pieces: [], noms: [] } : sourcesConversation(vive, appel.modifier || depart === 'requise')
    const source = pieces[0] ?? (noms[0] ? await this.dataUrlImage(noms[0]) : null)
    const video = await this.creerVideo(appel.invite, source, appel.negatif, vive.id)
    reponse.videos = [...(reponse.videos ?? []), video]
  }

  private async imageDansConversation(vive: Conversation, reponse: Message, permis: Outils) {
    const appel = lireAppel(reponse.outil ?? '')
    delete reponse.outil
    if (!appel) throw new Error('Décris l’image à créer.')
    const { pieces, noms } = permis.retouche ? sourcesConversation(vive, appel.modifier || !permis.creation) : { pieces: [], noms: [] }
    if (!permis.creation && !pieces.length && !noms.length) throw new Error('Aucune image à retoucher dans la discussion.')
    const sources = [...pieces, ...(await Promise.all(noms.map((n) => this.dataUrlImage(n))))]
    const image = await this.creerImage(appel.invite, sources, appel.negatif, vive.id)
    reponse.images = [...(reponse.images ?? []), image]
  }

  modelesVideo(role: RoleVideo) {
    return this.modeles.filter((m) => m.genre === 'videos' && roleVideo(m.fichier) === role)
  }

  get modeleVideoActif() {
    const liste = this.modelesVideo('modele')
    return liste.find((m) => m.fichier === this.reglagesVideo.modele)?.fichier ?? liste[0]?.fichier ?? ''
  }

  choisirModeleVideo(fichier: string) {
    const f = familleVideo(fichier)
    Object.assign(this.reglagesVideo, { modele: fichier, ...(f?.reglages ?? {}) })
  }

  composantsVideo(fichier: string) {
    return (familleVideo(fichier)?.composants ?? []).map((c) => ({ ...c, fichier: this.modelesVideo(c.role).find((m) => c.motif.test(m.fichier))?.fichier ?? '' }))
  }

  presentVideo(t: Telechargement) {
    return this.modeles.some((m) => m.genre === 'videos' && m.fichier === `${t.depot.replace('/', '__')}--${t.fichier.chemin.split('/').pop()}`)
  }

  async telechargerFamilleVideo(f: FamilleVideo) {
    for (const t of [f.modele, ...f.composants.map((c) => c.telechargement)]) if (!this.presentVideo(t)) await this.telecharger('videos', t.depot, t.fichier)
    if (!this.reglagesVideo.modele || !familleVideo(this.reglagesVideo.modele)) this.choisirModeleVideo(this.modelesVideo('modele').find((m) => f.motif.test(m.fichier))?.fichier ?? '')
  }

  async urlMedia(nom: string, type: string): Promise<string> {
    const brut = await pilote().invoke<ArrayBuffer>('ia_lire', { nom })
    return URL.createObjectURL(new Blob([brut], { type }))
  }

  async creerVideo(invite: string, source: string | null, negatif = '', conv?: string): Promise<VideoMessage> {
    if (this.generation || this.video) throw new Error('Une génération est déjà en cours.')
    const r = this.reglagesVideo
    const modele = this.modeleVideoActif
    const famille = familleVideo(modele)
    if (!famille) throw new Error('Aucun modèle de vidéos reconnu : télécharge un modèle conseillé.')
    if (famille.depart === 'requise' && !source) throw new Error(`${famille.nom} anime une image : joins une image de départ.`)
    const composants = this.composantsVideo(modele)
    const manquants = composants.filter((c) => !c.fichier)
    if (manquants.length) throw new Error(`${famille.nom} a besoin de : ${manquants.map((c) => c.telechargement.libelle).join(', ')}.`)
    const fichier = (role: RoleVideo) => composants.find((c) => c.role === role)?.fichier ?? ''
    const { largeur, hauteur } = FORMATS_VIDEO[r.format] ?? FORMATS_VIDEO[0]
    const id = nouvelId()
    this.video = { id, invite, part: 0, etape: 'preparation', conv }
    this.activite()
    try {
      const canal = await pilote().canal<{ part: number; etape?: string }>((m) => {
        if (this.video?.id === id) Object.assign(this.video, { part: m.part, etape: m.etape ?? this.video.etape })
        this.activite()
      })
      const requete = { id, modele, bruit: fichier('bruit') || null, vae: fichier('vae'), t5xxl: fichier('encodeur'), invite, negatif: negatif || r.negatif, largeur, hauteur, images: imagesVideo(r.duree, r.ips), ips: r.ips, etapes: r.etapes, guidage: r.guidage, decalage: r.decalage, graine: r.graine, source: famille.depart === 'aucune' ? null : source, ...(famille.rapide && r.etapes === famille.rapide.sigmas.length - 1 ? famille.rapide : {}) }
      const v = await appeler<{ nom: string; format: string; images: number; ips: number }>('ia_video', { requete, canal })
      await this.enregistrerIndex({ ...this.index, modeleVideos: modele, videos: [{ ...v, invite, modele, largeur, hauteur, date: Date.now() }, ...this.index.videos] })
      return { nom: v.nom, invite, format: v.format }
    } finally {
      this.annulees.delete(id)
      this.video = null
    }
  }

  async supprimerVideo(nom: string) {
    await appeler('ia_supprimer', { nom })
    await this.enregistrerIndex({ ...this.index, videos: this.index.videos.filter((v) => v.nom !== nom) })
  }

  private async generer(action: Action, p: DemandeImage, conv?: string): Promise<string> {
    if (this.generation || this.video) throw new Error('Une image ou une vidéo est déjà en cours de création.')
    const id = nouvelId()
    this.generation = { id, invite: p.invite, part: 0, action, conv }
    this.activite()
    try {
      const canal = await pilote().canal<{ part: number }>((m) => {
        if (this.generation?.id === id) this.generation.part = m.part
        this.activite()
      })
      const nom = await appeler<string>('ia_generer', { requete: { id, ...p, vae: p.vae || null, encodeur: p.encodeur || null, vision: p.vision || null, echantillonneur: p.echantillonneur || null, planificateur: p.planificateur || null }, canal })
      await this.enregistrerIndex({ ...this.index, [action === 'creation' ? 'modeleImages' : 'modeleRetouche']: p.modele, images: [{ nom, invite: p.invite, modele: p.modele, largeur: p.largeur, hauteur: p.hauteur, date: Date.now() }, ...this.index.images] })
      return nom
    } finally {
      this.annulees.delete(id)
      this.generation = null
    }
  }
}

export const ia = new EspaceIa()
