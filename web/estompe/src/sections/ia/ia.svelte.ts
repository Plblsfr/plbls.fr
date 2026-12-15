import { platform } from '../../lib/platform'
import { INDEX_VIDE, VERROUILLAGE_MS, messagesOpenAi, nouvelId, resumer, type Conversation, type Morceau, type Etat, type FichierHf, type Genre, type Index, type Modele } from './ia'

export interface Travail { id: string; libelle: string; recu: number; total: number | null; erreur?: string }

const pilote = () => {
  const d = platform.ia
  if (!d) throw new Error('IA locale indisponible sur cette plateforme')
  return d
}

export const appeler = <T = void>(cmd: string, args?: Record<string, unknown>) => pilote().invoke<T>(cmd, args)

export const texteErreur = (e: unknown) => (e instanceof Error ? e.message : String(e))

class EspaceIa {
  etat = $state<Etat | null>(null)
  index = $state<Index>(INDEX_VIDE)
  modeles = $state<Modele[]>([])
  travaux = $state<Travail[]>([])
  erreur = $state('')
  private minuterie: ReturnType<typeof setTimeout> | undefined

  get ouvert() { return !!this.etat?.deverrouille }

  async actualiser() {
    this.etat = await appeler<Etat>('ia_etat')
    if (this.etat.deverrouille) await this.charger()
  }

  private async charger() {
    const brut = await pilote().invoke<ArrayBuffer>('ia_lire', { nom: 'index' })
    this.index = brut.byteLength ? { ...INDEX_VIDE, ...JSON.parse(new TextDecoder().decode(brut)) } : { ...INDEX_VIDE }
    await this.chargerModeles()
    this.activite()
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
    this.index = { ...INDEX_VIDE }
    this.modeles = []
    await appeler('ia_verrouiller')
    await this.actualiser()
  }

  async effacer() {
    await appeler('ia_effacer')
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
    void appeler('ia_annuler', { id })
  }

  async installerMoteur(genre: Genre) {
    await this.suivre(`moteur-${genre}`, genre === 'texte' ? 'Moteur de texte (llama.cpp)' : 'Moteur d’images (stable-diffusion.cpp)', 'ia_moteur_installer', { genre })
    await this.actualiser()
  }

  async telecharger(genre: Genre, depot: string, f: FichierHf) {
    const fichier = `${depot.replace('/', '__')}--${f.chemin.split('/').pop()}`
    await this.suivre(`hf-${fichier}`, f.chemin.split('/').pop() ?? f.chemin, 'ia_hf_telecharger', { genre, depot, chemin: f.chemin })
    await this.chargerModeles()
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

  async discuter(c: Conversation, id: string, projecteur: string | null, recevoir: (m: Morceau) => void) {
    const canal = await pilote().canal<Morceau>(recevoir)
    await appeler('ia_discuter', { requete: { id, modele: c.modele, projecteur, contexte: c.contexte, corps: { messages: messagesOpenAi(c), temperature: c.temperature } }, canal })
  }

  async generer(p: { modele: string; invite: string; negatif: string; largeur: number; hauteur: number; etapes: number; guidage: number; graine: number }, progression: (part: number) => void, id = nouvelId()) {
    const canal = await pilote().canal<{ part: number }>((m) => progression(m.part))
    const nom = await appeler<string>('ia_generer', { requete: { id, ...p }, canal })
    await this.enregistrerIndex({ ...this.index, modeleImages: p.modele, images: [{ nom, invite: p.invite, modele: p.modele, largeur: p.largeur, hauteur: p.hauteur, date: Date.now() }, ...this.index.images] })
    return nom
  }
}

export const ia = new EspaceIa()
