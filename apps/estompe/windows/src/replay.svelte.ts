import { tick } from 'svelte'
import { voice } from '../../../../web/estompe/src/blocks/vocal/voice.svelte'
import { uploadVideoFile } from '../../../../web/estompe/src/blocks/videos/video'
import type { ContenuEspace, PageEspace } from '../../../../web/estompe/src/lib/platform'
import { prefs } from '../../../../web/estompe/src/lib/prefs.svelte'
import { hrefs, router } from '../../../../web/estompe/src/lib/route.svelte'
import { app } from '../../../../web/estompe/src/lib/store.svelte'
import type { ConvKey } from '../../../../web/estompe/src/lib/types'
import { notify } from '../../../../web/estompe/src/lib/ui'
import { invoke } from '../../crates/core/ts/tauri'
import { expirer } from './msg-overlay.svelte'
import { registerGlobalPtt } from './ptt-global.svelte'
import {
  ABSENT, ajouterMessage, CLE, dateClip, DEFAUTS, ecrireReglages, ESPACE, ETAT_INITIAL, jeuDe, jeuxDe, libelleMicro, lireReglages, messageClip, messageErreur, messageEtat, PAGE_MONTAGES, PAGE_REGLAGES, raccourciPris, reglagesMoteur,
  sousTitreClip, titreNom, trierClips,
  type Clip, type ClipEnregistre, type Disponibilite, type ErreurReplay, type Etat, type MessageOverlay, type Options, type ReglagesMoteur, type ReglagesReplay, type Stockage,
} from './replay'

export interface Travail { id: string; libelle: string; pct?: number; source?: string; arret?: string; annuler?: () => void }
export interface AEnvoyer { nom: string; clip?: Clip; voix?: boolean; apres?: () => Promise<Clip> }

export const replay = $state<{
  present: boolean; reglages: ReglagesReplay; dispo: Disponibilite | null; options: Options | null; erreurOptions: string; etat: Etat
  clips: Clip[]; clipsLus: boolean; erreurClips: string; aLire: string; stockage: Stockage | null; microLibelle: string | null; messages: MessageOverlay[]; travaux: Travail[]
  aEnvoyer: AEnvoyer | null; raccourciRefuse: boolean; essai: number
}>({
  present: false, reglages: { ...DEFAUTS }, dispo: null, options: null, erreurOptions: '', etat: ETAT_INITIAL,
  clips: [], clipsLus: false, erreurClips: '', aLire: '', stockage: null, microLibelle: null, messages: [], travaux: [],
  aEnvoyer: null, raccourciRefuse: false, essai: 0,
})

export const texteErreur = (e: unknown) => (typeof e === 'string' ? e : e instanceof Error ? e.message : String(e))
export function refusNom(e: unknown): string {
  const t = texteErreur(e)
  return /porte déjà ce nom/.test(t) ? 'Un autre clip s’appelle déjà comme ça. Choisis un autre nom.' : /invalide/.test(t) ? 'Windows n’accepte pas ce nom. Choisis-en un autre.' : `${t[0].toUpperCase()}${t.slice(1)}`
}
let convertir = (chemin: string) => chemin
export const urlFichier = (chemin: string) => convertir(chemin)

const moteur = () => reglagesMoteur($state.snapshot(replay.reglages), { libelle: replay.microLibelle, reduction: prefs.noise, gain: prefs.micGain / 100 })

function enregistrer() {
  try { localStorage.setItem(CLE, ecrireReglages($state.snapshot(replay.reglages))) } catch { return }
}

export function regler(patch: Partial<ReglagesReplay>) {
  Object.assign(replay.reglages, patch)
  enregistrer()
}

export async function chargerMateriel() {
  try {
    replay.dispo = await invoke<Disponibilite>('replay_disponible')
  } catch (e) {
    replay.dispo = { disponible: false, raison: texteErreur(e), encodeur: null }
  }
  if (!replay.dispo.disponible) { replay.options = null; return }
  try {
    replay.options = await invoke<Options>('replay_options', { reglages: moteur() })
    replay.erreurOptions = ''
  } catch (e) {
    replay.options = null
    replay.erreurOptions = texteErreur(e)
  }
}

export async function chargerClips() {
  try {
    replay.clips = await invoke<Clip[]>('replay_clips')
    replay.clipsLus = true
    replay.erreurClips = ''
    replay.stockage = await invoke<Stockage>('replay_stockage')
  } catch (e) {
    console.error('[clips] lecture du dossier', e)
    replay.clipsLus = false
    replay.stockage = null
    replay.erreurClips = 'Tes clips ne sont pas effacés. Si tu les ranges sur un disque externe, rebranche-le.'
  }
}

let file: Promise<unknown> = Promise.resolve()
let envoye = ''
let rangement = ''

function configurer(r: ReglagesMoteur) {
  const cle = JSON.stringify(r)
  if (cle === envoye) return
  envoye = cle
  file = file.then(async () => {
    await invoke('replay_configurer', { reglages: r })
    const lieu = JSON.stringify([r.dossier, r.quotaOctets])
    if (lieu !== rangement) { rangement = lieu; await chargerClips() }
    if (replay.dispo) await chargerMateriel()
  }).catch((e) => notify.fail(texteErreur(e)))
}

const delais = new Map<string, ReturnType<typeof setTimeout>>()
let numero = 0

function annoncer(m: Omit<MessageOverlay, 'id'>) {
  const id = `r${++numero}`
  replay.messages = ajouterMessage(replay.messages, { ...m, id })
  expirer(delais, id, () => { replay.messages = replay.messages.filter((x) => x.id !== id); return true })
}

export const sauvegarderClip = () => invoke('replay_sauvegarder').catch((e) => notify.fail(texteErreur(e)))
export const reglagesAppliques = () => tick().then(() => file)
export const ouvrirDossier = () => invoke('replay_ouvrir_dossier').catch((e) => notify.fail(texteErreur(e)))

export async function renommerClip(clip: Clip, nom: string) {
  await invoke<string>('replay_renommer', { chemin: clip.chemin, nom })
  await chargerClips()
}

export async function supprimerClips(chemins: string[]) {
  await invoke('replay_supprimer', { chemins })
  await chargerClips()
}

export class TropGros extends Error {}

export const envoiArrete = (e: unknown) => e instanceof DOMException && e.name === 'AbortError'
export const nouvelEnvoi = () => `envoi:${++numero}`

const arretDe = (signal: AbortSignal) => new Promise<never>((_, ko) => signal.addEventListener('abort', () => ko(signal.reason), { once: true }))

export async function envoyerClip(id: string, clip: Clip, conv: ConvKey, vers: string, mode: 'direct' | 'h264' | 'leger') {
  const arret = new AbortController()
  const { signal } = arret
  replay.travaux.push({ id, libelle: `Envoi de « ${titreNom(clip.nom)} » ${vers}`, arret: 'Arrêter', annuler: () => arret.abort() })
  const avancer = (fait: number, total: number) => { const t = replay.travaux.find((x) => x.id === id); if (t && total) t.pct = Math.round((fait / total) * 100) }
  try {
    const chemin = mode === 'direct' ? clip.chemin : await Promise.race([invoke<string>('replay_vers_h264', { chemin: clip.chemin, tailleMaxOctets: mode === 'leger' ? app.limits.video : null }), arretDe(signal)])
    const blob = await fetch(urlFichier(chemin), { signal }).then((r) => r.blob()).catch((e) => { throw envoiArrete(e) ? e : new Error('Le fichier de ce clip est introuvable : il a peut-être été déplacé.') })
    if (blob.size > app.limits.video) throw new TropGros()
    const piece = await uploadVideoFile(new File([blob], `${clip.nom}.mp4`, { type: 'video/mp4' }), avancer, signal)
    signal.throwIfAborted()
    await app.send(conv, '', [piece.id])
  } finally {
    replay.travaux = replay.travaux.filter((t) => t.id !== id)
  }
}

export function proposerEnvoi(e: AEnvoyer) {
  if (router.page.name !== 'space' || router.page.space !== ESPACE) router.go(hrefs.space(ESPACE))
  replay.aEnvoyer = e
}

export async function demarrerReplay() {
  try {
    convertir = (await import('@tauri-apps/api/core')).convertFileSrc
    const etat = await invoke<Etat>('replay_etat')
    if (etat.raison === ABSENT) return
    replay.etat = etat
  } catch { return }
  let brut: string | null = null
  try { brut = localStorage.getItem(CLE) } catch { brut = null }
  replay.reglages = lireReglages(brut)
  enregistrer()
  replay.present = true
  const { listen } = await import('@tauri-apps/api/event')
  void listen<Etat>('replay://etat', ({ payload }) => {
    const message = messageEtat(replay.etat, payload)
    const source = replay.etat.jeu !== payload.jeu
    replay.etat = payload
    if (message) annoncer(message)
    if (source && replay.dispo) void chargerMateriel()
    if (source && payload.jeu && replay.raccourciRefuse) replay.essai++
  })
  void listen<ClipEnregistre>('replay://clip', ({ payload }) => {
    annoncer(messageClip(payload))
    void chargerClips()
  })
  void listen<ErreurReplay>('replay://erreur', ({ payload }) => {
    annoncer(messageErreur(payload))
    notify.fail(messageErreur(payload).texte)
    if (payload.code === 'quota') void chargerClips()
  })
  $effect.root(() => {
    $effect(() => configurer(moteur()))
    $effect(() => {
      const id = prefs.micId
      if (!replay.reglages.micro) return
      let stop = false
      navigator.mediaDevices.enumerateDevices().then((l) => { if (!stop) replay.microLibelle = libelleMicro(l, id) }).catch(() => { if (!stop) replay.microLibelle = null })
      return () => { stop = true }
    })
    $effect(() => {
      void replay.essai
      if (!replay.reglages.actif) { replay.raccourciRefuse = false; return }
      const touche = replay.reglages.raccourci
      let liberer: (() => Promise<void>) | null = null
      let stop = false
      registerGlobalPtt(touche, (on) => { if (on) void sauvegarderClip() })
        .then((r) => { if (stop) void r(); else { liberer = r; replay.raccourciRefuse = false } })
        .catch(() => {
          if (stop) return
          replay.raccourciRefuse = true
          if (replay.etat.jeu) annoncer({ genre: 'erreur', texte: raccourciPris(touche) })
        })
      return () => { stop = true; void liberer?.() }
    })
    $effect(() => {
      const actif = voice.screen
      if (!replay.reglages.actif) return
      void invoke('replay_partage', { actif }).catch(() => {})
    })
  })
  if (replay.reglages.actif) void chargerMateriel()
}

export const pagesClips = (): PageEspace[] => [
  ...jeuxDe(replay.clips).map((j) => ({ label: j.jeu, section: encodeURIComponent(j.jeu) })),
  { label: 'Montages en cours', section: PAGE_MONTAGES },
  { label: 'Réglages des clips', section: PAGE_REGLAGES, mots: 'Activer les clips, Durée gardée, Qualité, Résolution, Images par seconde, Raccourci, Montrer la flèche de la souris dans le clip (curseur), Enregistrer mon micro, Jeux, Dossier et place, Dossier des clips, Place maximale', reglage: true },
]

export async function contenusClips(): Promise<ContenuEspace[]> {
  if (!replay.clips.length) replay.clips = await invoke<Clip[]>('replay_clips')
  return trierClips(replay.clips).map((c) => ({
    id: c.chemin, titre: titreNom(c.nom), detail: sousTitreClip(c), mots: `${jeuDe(c)} ${dateClip(c.date)}`,
    ouvrir: () => { replay.aLire = c.chemin; router.go(hrefs.space(ESPACE)) },
  }))
}
