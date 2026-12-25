import { octets } from '@plbls/ui-svelte'
import { enumerer, lireNomClip } from '../../../../web/estompe/src/lib/format'
import type { NoiseMode, OverlayCorner } from '../../../../web/estompe/src/lib/prefs.svelte'
import { rang } from '../../../../web/estompe/src/lib/search'
import { touchesLisibles } from '../../../../web/estompe/src/lib/touches'

export type Resolution = '720p' | '1080p' | '1440p' | '4k' | 'native'
export type Qualite = 'basse' | 'moyenne' | 'haute'
export type Codec = 'h264' | 'hevc'

export interface ReglagesReplay {
  actif: boolean; resolution: Resolution; ips: number; dureeS: number; qualite: Qualite; micro: boolean; curseur: boolean
  raccourci: string; dossier: string | null; dossierPrecedent?: string | null; quotaGo: number; jeuxAjoutes: string[]; jeuxExclus: string[]
}
export interface Voix { libelle: string | null; reduction: NoiseMode; gain: number }
export interface ReglagesMoteur {
  actif: boolean; resolution: Resolution; ips: number; dureeS: number; qualite: Qualite; micro: boolean; microLibelle: string | null; microReduction: NoiseMode
  microGain: number; curseur: boolean; dossier: string | null; quotaOctets: number; jeuxAjoutes: string[]; jeuxExclus: string[]
}
export interface Disponibilite { disponible: boolean; raison: string | null; encodeur: string | null }
export interface Options {
  resolutions: { id: Resolution; disponible: boolean; raison: string | null }[]; cadences: { ips: number; disponible: boolean; raison: string | null }[]
  dureeMaxS: number; raisonDuree: string | null; codec: Codec; debitKbps: number; memoireOctets: number
}
export interface Etat { etat: 'inactif' | 'arme' | 'pause' | 'indisponible'; jeu: string | null; raison: string | null; codec: Codec | null; largeur: number; hauteur: number; ips: number; microParDefaut: boolean }
export interface Clip {
  chemin: string; nom: string; jeu: string | null; date: string; dureeS: number; tailleOctets: number; vignette: string | null
  codec: Codec | null; largeur: number; hauteur: number; ips: number; pistesAudio: number; voix?: boolean; origine?: string | null
}
export interface Fenetre { nom: string; chemin: string }
export interface ClipEnregistre { chemin: string; nom: string; jeu: string; dureeS: number; tailleOctets: number }
export interface Stockage { utiliseOctets: number; quotaOctets: number; depasse: boolean; plusAnciens: string[] }
export interface ErreurReplay { code: string; message: string }
export interface MessageOverlay { id: string; genre: 'ok' | 'info' | 'erreur'; texte: string }
export interface EtatOverlay { indicateur: boolean; micro: boolean; messages: MessageOverlay[] }

export const CLE = 'estompe.replay'
export const ESPACE = 'clips'
export const PAGE_REGLAGES = ':reglages'
export const PAGE_MONTAGES = ':montages'
export const ABSENT = 'instant replay absent de ce build'
export const GO = 1024 ** 3
export const DUREE_MIN_S = 15
export const DUREE_MAX_S = 300
export const QUOTA_MIN_GO = 1
export const RESOLUTIONS: readonly [Resolution, string][] = [['720p', '720p'], ['1080p', '1080p'], ['1440p', '1440p'], ['4k', '4K'], ['native', 'Celle du jeu']]
const HAUTEURS: Record<Resolution, number> = { '720p': 720, '1080p': 1080, '1440p': 1440, '4k': 2160, native: 0 }
export const CADENCES: readonly number[] = [30, 60, 120, 144]
export const QUALITES: readonly [Qualite, string][] = [['basse', 'Basse'], ['moyenne', 'Moyenne'], ['haute', 'Haute']]
export const CODECS: Record<Codec, string> = { h264: 'H.264', hevc: 'HEVC (H.265)' }
export const VOIX_NEUTRE: Voix = { libelle: null, reduction: 'strong', gain: 1 }
export const ETAT_INITIAL: Etat = { etat: 'inactif', jeu: null, raison: null, codec: null, largeur: 0, hauteur: 0, ips: 0, microParDefaut: false }
export const DEFAUTS: ReglagesReplay = {
  actif: false, resolution: '1080p', ips: 60, dureeS: 30, qualite: 'haute', micro: false, curseur: false,
  raccourci: 'Alt+F10', dossier: null, quotaGo: 20, jeuxAjoutes: [], jeuxExclus: [],
}

const borner = (n: unknown, min: number, max: number, defaut: number) => (typeof n === 'number' && Number.isFinite(n) ? Math.min(max, Math.max(min, Math.round(n))) : defaut)
const textes = (l: unknown) => (Array.isArray(l) ? [...new Set(l.filter((x): x is string => typeof x === 'string' && !!x.trim()).map((x) => x.trim()))].slice(0, 200) : [])

export function lireReglages(brut: string | null): ReglagesReplay {
  let p: Partial<ReglagesReplay> = {}
  try { p = JSON.parse(brut ?? '{}') ?? {} } catch { p = {} }
  if (typeof p !== 'object') p = {}
  return {
    actif: p.actif === true,
    resolution: RESOLUTIONS.some(([id]) => id === p.resolution) ? p.resolution! : DEFAUTS.resolution,
    ips: CADENCES.includes(p.ips!) ? p.ips! : DEFAUTS.ips,
    dureeS: borner(p.dureeS, DUREE_MIN_S, DUREE_MAX_S, DEFAUTS.dureeS),
    qualite: QUALITES.some(([id]) => id === p.qualite) ? p.qualite! : DEFAUTS.qualite,
    micro: p.micro === true,
    curseur: p.curseur === true,
    raccourci: typeof p.raccourci === 'string' && p.raccourci ? p.raccourci : DEFAUTS.raccourci,
    dossier: typeof p.dossier === 'string' && p.dossier.trim() ? p.dossier : null,
    dossierPrecedent: p.dossierPrecedent === null || (typeof p.dossierPrecedent === 'string' && p.dossierPrecedent.trim()) ? p.dossierPrecedent : undefined,
    quotaGo: borner(p.quotaGo, QUOTA_MIN_GO, 100_000, DEFAUTS.quotaGo),
    jeuxAjoutes: textes(p.jeuxAjoutes),
    jeuxExclus: textes(p.jeuxExclus),
  }
}

export const ecrireReglages = (r: ReglagesReplay) => JSON.stringify(r)

export function reglagesMoteur(r: ReglagesReplay, voix: Voix): ReglagesMoteur {
  const v = r.micro ? voix : VOIX_NEUTRE
  return {
    actif: r.actif, resolution: r.resolution, ips: r.ips, dureeS: r.dureeS, qualite: r.qualite, micro: r.micro,
    microLibelle: v.libelle, microReduction: v.reduction, microGain: Number.isFinite(v.gain) ? Math.min(3, Math.max(0, v.gain)) : 1,
    curseur: r.curseur, dossier: r.dossier, quotaOctets: r.quotaGo * GO, jeuxAjoutes: [...r.jeuxAjoutes], jeuxExclus: [...r.jeuxExclus],
  }
}

export function libelleMicro(peripheriques: Pick<MediaDeviceInfo, 'kind' | 'deviceId' | 'label'>[], micId: string): string | null {
  if (!micId || micId === 'default') return null
  return peripheriques.find((d) => d.kind === 'audioinput' && d.deviceId === micId)?.label.trim().slice(0, 256) || null
}

export const nomExecutable = (chemin: string) => chemin.split(/[\\/]/).pop()!.trim()
export const nomJeu = (chemin: string) => nomExecutable(chemin).replace(/\.exe$/i, '')

export function ajouterJeu(liste: string[], valeur: string): string[] {
  const v = valeur.trim()
  return !v || liste.some((x) => x.toLowerCase() === v.toLowerCase()) ? liste : [...liste, v]
}

export interface JeuPropose { nom: string; valeur: string; ouvert: boolean }

export function jeuxProposes(fenetres: Fenetre[], clips: Pick<Clip, 'jeu'>[], deja: string[], ajout: boolean): JeuPropose[] {
  const pris = new Set(deja.map((x) => nomJeu(x).toLowerCase()))
  const ouverts = fenetres.map((f) => ({ nom: f.nom, valeur: ajout ? f.chemin : nomExecutable(f.chemin), ouvert: true }))
  const connus = ajout ? [] : jeuxDe(clips).filter((j) => j.jeu !== SANS_JEU).map((j) => ({ nom: j.jeu, valeur: j.jeu, ouvert: false }))
  return [...ouverts, ...connus].filter((j) => {
    const noms = [j.nom.toLowerCase(), nomJeu(j.valeur).toLowerCase()]
    if (noms.some((n) => pris.has(n))) return false
    for (const n of noms) pris.add(n)
    return true
  })
}

export function dureeTampon(s: number): string {
  if (s < 60) return `${s} s`
  return s % 60 ? `${Math.floor(s / 60)} min ${String(s % 60).padStart(2, '0')}` : `${s / 60} min`
}

export function dureeClip(s: number): string {
  const t = Math.max(0, Math.round(s))
  return `${Math.floor(t / 60)}:${String(t % 60).padStart(2, '0')}`
}

export const taille = (n: number) => octets(n)

export const dureeEnMots = (s: number) => (s >= 120 && s % 60 === 0 ? `les ${s / 60} dernières minutes` : `les ${s} dernières secondes`)

const suiteRaison = (raison: string | null) => (raison ? ` : ${raison}` : '')
export function phraseEtat(e: Pick<Etat, 'etat' | 'jeu' | 'raison'>, r: Pick<ReglagesReplay, 'actif' | 'dureeS'>): string {
  if (!r.actif) return 'Désactivé : rien n’est enregistré.'
  if (e.etat === 'arme') return `Prêt : ${dureeEnMots(r.dureeS)} de ta partie${e.jeu ? ` sur ${e.jeu}` : ''} sont gardées.`
  if (e.etat === 'pause') return `En pause${suiteRaison(e.raison)}. Le début de ta partie est gardé.`
  if (e.etat === 'indisponible') return `Aucun clip possible pour l’instant${suiteRaison(e.raison)}.`
  return 'En attente d’un jeu.'
}

export const nomDossier = (dossier: string | null) => dossier ?? 'ton dossier Vidéos'
export function phraseDossier(clips: number, montages: number, ancien: string | null, nouveau: string | null): string {
  const quoi = [clips && (clips > 1 ? `tes ${clips} clips` : 'ton clip'), montages && (montages > 1 ? `tes ${montages} montages` : 'ton montage')].filter(Boolean)
  const suite = `Les nouveaux iront dans ${nomDossier(nouveau)}.`
  if (!quoi.length) return suite
  const sujet = quoi.join(' et ')
  const plusieurs = clips + montages > 1
  return `${sujet[0].toUpperCase()}${sujet.slice(1)} ${plusieurs ? 'restent' : 'reste'} dans ${nomDossier(ancien)} et ne ${plusieurs ? 'seront' : 'sera'} plus ${plusieurs ? 'affichés' : 'affiché'} ici. ${suite}`
}

export const raccourciPris = (raccourci: string) => `${touchesLisibles(raccourci)} est déjà pris par un autre logiciel : aucun clip ne sera enregistré.`

export const partUtilisee = (s: Pick<Stockage, 'utiliseOctets' | 'quotaOctets'>) => (s.quotaOctets > 0 ? Math.min(100, Math.round((s.utiliseOctets / s.quotaOctets) * 100)) : 0)

const dateFmt = new Intl.DateTimeFormat('fr-FR', { day: 'numeric', month: 'long', year: 'numeric', hour: '2-digit', minute: '2-digit' })
export function dateClip(iso: string): string {
  const d = new Date(iso)
  return Number.isNaN(d.getTime()) ? '' : dateFmt.format(d)
}

const heureFmt = new Intl.DateTimeFormat('fr-FR', { hour: '2-digit', minute: '2-digit' })
const jourFmt = new Intl.DateTimeFormat('fr-FR', { day: 'numeric', month: 'long' })
const jourAnneeFmt = new Intl.DateTimeFormat('fr-FR', { day: 'numeric', month: 'long', year: 'numeric' })
export function quand(d: Date, maintenant = new Date()): string {
  const jours = Math.round((new Date(maintenant.getFullYear(), maintenant.getMonth(), maintenant.getDate()).getTime() - new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()) / 864e5)
  const jour = jours === 0 ? 'Aujourd’hui' : jours === 1 ? 'Hier' : (d.getFullYear() === maintenant.getFullYear() ? jourFmt : jourAnneeFmt).format(d)
  return `${jour}, ${heureFmt.format(d)}`
}

const sansExtension = (nom: string) => nom.replace(/\.mp4$/i, '')
export function titreNom(nom: string, maintenant?: Date): string {
  const auto = lireNomClip(sansExtension(nom))
  return auto ? quand(auto.date, maintenant) + auto.suite : sansExtension(nom)
}
export const nomDonne = (nom: string) => (lireNomClip(nom) ? '' : nom)
export function sousTitreClip(c: Pick<Clip, 'nom' | 'jeu' | 'date'>, maintenant?: Date): string {
  const [auto, d] = [lireNomClip(c.nom), new Date(c.date)]
  return [c.jeu?.trim() || auto?.jeu || SANS_JEU, !auto && !Number.isNaN(d.getTime()) && quand(d, maintenant)].filter(Boolean).join(' · ')
}
export const nomComplet = (c: Pick<Clip, 'nom' | 'jeu'>) => { const auto = lireNomClip(c.nom); return auto ? `${titreNom(c.nom)}, ${c.jeu?.trim() || auto.jeu}` : c.nom }

export const avecVoix = (c: Pick<Clip, 'voix' | 'pistesAudio'>) => c.voix ?? c.pistesAudio > 1
export function detailsClip(c: Pick<Clip, 'tailleOctets' | 'hauteur' | 'pistesAudio' | 'voix'>, reglee: Resolution): string {
  const attendue = HAUTEURS[reglee]
  return [taille(c.tailleOctets), c.hauteur && attendue && c.hauteur !== attendue && `${c.hauteur}p`, avecVoix(c) && 'avec ta voix'].filter(Boolean).join(' · ')
}

const instant = (c: Pick<Clip, 'date'>) => Date.parse(c.date) || 0
export const SANS_JEU = 'Autres'
export const jeuDe = (c: Pick<Clip, 'jeu'>) => c.jeu?.trim() || SANS_JEU

export function trierClips<T extends Pick<Clip, 'date' | 'jeu' | 'nom'>>(clips: T[], jeu?: string): T[] {
  return clips.filter((c) => !jeu || jeuDe(c) === jeu).sort((a, b) => instant(b) - instant(a) || a.nom.localeCompare(b.nom, 'fr'))
}

export const trouverClips = <T extends Pick<Clip, 'nom' | 'jeu' | 'date'>>(clips: T[], recherche: string): T[] =>
  recherche.trim() ? clips.filter((c) => rang(recherche, titreNom(c.nom), `${sousTitreClip(c)} ${dateClip(c.date)}`) >= 0) : clips

export function clipsALiberer<T extends Pick<Clip, 'date' | 'tailleOctets'>>(clips: T[], s: Pick<Stockage, 'utiliseOctets' | 'quotaOctets'>): T[] {
  let reste = s.utiliseOctets - s.quotaOctets * 0.75
  return [...clips].sort((a, b) => instant(a) - instant(b)).filter((c) => { const prendre = reste > 0; if (prendre) reste -= c.tailleOctets; return prendre })
}

export const PLACE_BIENTOT = 90

export function montagesTouches(clips: Pick<Clip, 'chemin'>[], projets: { nom: string; clips: string[] }[]): string {
  const noms = new Set(clips.map((c) => nomExecutable(c.chemin)))
  const touches = projets.filter((p) => p.clips.some((c) => noms.has(c))).map((p) => `« ${titreNom(p.nom)} »`)
  if (!touches.length) return ''
  const sujet = clips.length > 1 ? 'Certains servent' : 'Il sert'
  return touches.length > 1 ? ` ${sujet} dans tes montages ${enumerer(touches, Infinity)}, qui perdront ces passages.` : ` ${sujet} dans ton montage ${touches[0]}, qui perdra ${clips.length > 1 ? 'ces passages' : 'ce passage'}.`
}

export function plageClips(ordre: string[], de: string, a: string): string[] {
  const [i, j] = [ordre.indexOf(de), ordre.indexOf(a)]
  return i < 0 || j < 0 ? [a] : ordre.slice(Math.min(i, j), Math.max(i, j) + 1)
}

export function jeuxDe(clips: Pick<Clip, 'jeu'>[]): { jeu: string; nombre: number }[] {
  const n = new Map<string, number>()
  for (const c of clips) n.set(jeuDe(c), (n.get(jeuDe(c)) ?? 0) + 1)
  return [...n].map(([jeu, nombre]) => ({ jeu, nombre })).sort((a, b) => Number(a.jeu === SANS_JEU) - Number(b.jeu === SANS_JEU) || a.jeu.localeCompare(b.jeu, 'fr', { sensitivity: 'base' }))
}

export type Envoi = 'direct' | 'h264' | 'leger' | 'refus'
const DEBIT_MIN_KBPS = 300
const AUDIO_KBPS = 128

export function decisionEnvoi(clip: Pick<Clip, 'codec' | 'tailleOctets' | 'pistesAudio' | 'dureeS'>, limite: number): Envoi {
  if (clip.tailleOctets > limite) {
    const debit = (limite * 8) / 1000 / Math.max(1, clip.dureeS) * 0.95 - AUDIO_KBPS
    return clip.dureeS > 0 && debit < DEBIT_MIN_KBPS ? 'refus' : 'leger'
  }
  return clip.codec === 'h264' && clip.pistesAudio <= 1 ? 'direct' : 'h264'
}

export function messageEtat(avant: Etat, apres: Etat): Omit<MessageOverlay, 'id'> | null {
  const change = avant.etat !== apres.etat || avant.raison !== apres.raison
  if (apres.etat === 'pause' && change) return { genre: 'info', texte: `Clips en pause${suiteRaison(apres.raison)}` }
  if (apres.etat === 'indisponible' && change) return { genre: 'erreur', texte: `Aucun clip possible pour l’instant${suiteRaison(apres.raison)}` }
  if (apres.etat === 'arme' && avant.etat === 'pause') return { genre: 'info', texte: 'Clips : c’est reparti' }
  if (apres.etat === 'arme' && apres.microParDefaut && !(avant.etat === 'arme' && avant.microParDefaut)) return { genre: 'info', texte: 'Micro choisi introuvable : le micro par défaut de Windows est enregistré' }
  return null
}

export const messageClip = (c: Pick<ClipEnregistre, 'dureeS'>): Omit<MessageOverlay, 'id'> => ({ genre: 'ok', texte: `Clip enregistré (${dureeClip(c.dureeS)})` })
export const messageErreur = (e: ErreurReplay): Omit<MessageOverlay, 'id'> => ({ genre: 'erreur', texte: e.message || `Un clip n’a pas pu être enregistré (${e.code})` })

export const MESSAGES_MAX = 3
export const TAILLE_OVERLAY = { l: 320, indicateur: 26, ligne: 44, ecart: 6 }

export const ajouterMessage = (liste: MessageOverlay[], m: MessageOverlay, max = MESSAGES_MAX) => [...liste, m].slice(-max)

export function etatOverlay(etat: Pick<Etat, 'etat'>, r: Pick<ReglagesReplay, 'actif' | 'micro'>, messages: MessageOverlay[]): EtatOverlay | null {
  const indicateur = r.actif && etat.etat === 'arme'
  return indicateur || messages.length ? { indicateur, micro: indicateur && r.micro, messages } : null
}

export function tailleOverlay(s: EtatOverlay) {
  const { l, indicateur, ligne, ecart } = TAILLE_OVERLAY
  const lignes = s.messages.length + (s.indicateur ? 1 : 0)
  return { w: l, h: Math.max(1, (s.indicateur ? indicateur : 0) + s.messages.length * ligne + Math.max(0, lignes - 1) * ecart) }
}

export const coinOverlay = (participants: OverlayCorner): OverlayCorner => (participants === 'tr' ? 'tl' : 'tr')
