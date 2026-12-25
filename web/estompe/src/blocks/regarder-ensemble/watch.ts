import type { ChannelKind, SessionKind, WatchItem, WatchState } from '../../lib/types'

/** Type de salon où se lance une session : les films dans un salon cinéma, le reste dans un salon vocal. */
export const roomKind = (kind: SessionKind): ChannelKind => (kind === 'cinema' ? 'cinema' : 'voice')

const SANS_TITRE: Record<string, string> = {
  youtube: 'Vidéo YouTube', ytmusic: 'Morceau YouTube Music', twitch_vod: 'Vidéo Twitch', twitch_clip: 'Extrait Twitch', twitch_live: 'Direct Twitch', vimeo: 'Vidéo Vimeo', dailymotion: 'Vidéo Dailymotion', film: 'Film',
}

export function titreVideo(v: Pick<WatchItem, 'provider' | 'video' | 'meta'>): string {
  if (v.meta?.title) return v.meta.title
  if (v.provider !== 'file' && v.provider !== 'page') return SANS_TITRE[v.provider] ?? 'Vidéo'
  const nom = v.video.split(/[?#]/)[0].split('/').pop() ?? ''
  try {
    return decodeURIComponent(nom) || 'Fichier vidéo'
  } catch {
    return nom
  }
}

export type Situation = 'libre' | 'meme' | 'autre'

/** Ce qui se passe déjà dans un salon : rien, le film demandé, ou autre chose. */
export function situation(s: Pick<WatchState, 'provider' | 'video'> | undefined, links: string[]): Situation {
  return !s ? 'libre' : s.provider === 'film' && links[0] === `film:${s.video}` ? 'meme' : 'autre'
}

export const peutPiloter = (s: Pick<WatchState, 'host' | 'host_only'> | undefined, moi: string) => !s?.host_only || s.host === moi

/** Salon où l'un de ces titres est en cours. */
export const salonDuFilm = (etats: Record<string, { state: Pick<WatchState, 'provider' | 'video'> }>, ids: string[], ouvert: (salon: string) => boolean) =>
  Object.keys(etats).find((c) => etats[c].state.provider === 'film' && ids.includes(etats[c].state.video) && ouvert(c))

/** « Léa et Mia y sont » : qui est déjà dans le salon. */
export function presents(noms: string[]): string {
  if (!noms.length) return 'Personne pour l’instant'
  if (noms.length === 1) return `${noms[0]} y est`
  const cites = noms.length > 3 ? noms.slice(0, 2) : noms.slice(0, -1)
  const reste = noms.length > 3 ? `${noms.length - 2} autres` : noms[noms.length - 1]
  return `${cites.join(', ')} et ${reste} y sont`
}

/** Décalage entre l'horloge du serveur et la nôtre (ms) : à ajouter à `Date.now()` pour obtenir l'heure du serveur. */
export const clockOffset = (serverNow: string, clientNow = Date.now()) => Date.parse(serverNow) - clientNow

/** Position attendue (secondes) : position enregistrée + temps écoulé depuis l'horodatage du serveur, à la vitesse de lecture. */
export function expectedPosition(s: Pick<WatchState, 'playing' | 'pos' | 'rate' | 'at'>, offset: number, clientNow = Date.now()): number {
  if (!s.playing) return s.pos
  return Math.max(0, s.pos + Math.max(0, (clientNow + offset - Date.parse(s.at)) / 1000) * s.rate)
}

/** Un état plus ancien que celui déjà appliqué (évènements croisés) ne doit jamais l'écraser ; à égalité, c'est le même état de lecture. */
export const stale = (cur: { rev: number } | undefined, next: { rev: number }) => !!cur && next.rev < cur.rev

export const SEEK_ABOVE = 1 // écart (s) au-delà duquel on se place directement à la bonne position
export const IGNORE_BELOW = 0.15 // écart (s) toléré quand la vitesse se règle finement
export const IGNORE_COARSE = 0.4
export const NUDGE = 0.25 // YouTube n'accepte que les vitesses par pas de 0,25

export type Fix = { seek: number } | { rate: number; ms: number } | null

/**
 * Recalage d'un lecteur dont la position dépasse l'attendue de `drift` secondes (négatif : en retard).
 * Petit écart : un cran de vitesse (`step`) pendant la durée qui comble l'écart ; grand écart : saut direct ; le lecteur au milieu d'un saut
 * ou d'un chargement n'est pas corrigé (appelant). Un cran grossier s'entend : l'écart toléré est alors plus large.
 */
export function correction(drift: number, expected: number, rate: number, step = NUDGE): Fix {
  const d = Math.abs(drift)
  if (d >= SEEK_ABOVE) return { seek: expected }
  if (d < (step < NUDGE ? IGNORE_BELOW : IGNORE_COARSE)) return null
  const faster = drift < 0
  const target = Math.round((faster ? rate + step : rate - step) * 100) / 100
  if (target < 0.25 || target > 2) return { seek: expected }
  return { rate: target, ms: Math.round((d / step) * 1000) }
}

/** Message affiché pour un code d'erreur du lecteur YouTube (IFrame API). */
export function playerError(code: number): string {
  switch (code) {
    case 2: return 'Lien de vidéo invalide.'
    case 5: return 'Cette vidéo ne peut pas être lue ici.'
    case 100: return 'Vidéo introuvable : supprimée ou privée.'
    case 101:
    case 150: return "Le propriétaire de la vidéo n'autorise pas sa lecture dans une autre application."
    case 153: return 'YouTube refuse de lire cette vidéo ici.'
    default: return 'Lecture impossible.'
  }
}

/** Texte discret de la dernière action (« X a mis en pause »), vide pour les actions automatiques. */
export function lastAction(s: Pick<WatchState, 'act' | 'by'>, musique = false): string {
  const who = s.by || 'Quelqu’un'
  switch (s.act) {
    case 'play': return `${who} a relancé la lecture`
    case 'pause': return `${who} a mis en pause`
    case 'seek': return `${who} a changé la position`
    case 'rate': return `${who} a changé la vitesse`
    case 'video': return `${who} a lancé ${musique ? 'un morceau' : 'une vidéo'}`
    case 'wait': return `Lecture en pause : ${who} charge ${musique ? 'le morceau' : 'la vidéo'}`
    default: return ''
  }
}

export function waitingText(waiting: string[] | undefined, me: string, people: { user_id: string; pseudo: string }[]): string {
  if (!waiting?.length) return ''
  const others = waiting.filter((id) => id !== me).map((id) => people.find((p) => p.user_id === id)?.pseudo ?? 'quelqu’un')
  const names = waiting.includes(me) ? ['ton appareil', ...others] : others
  const list = names.length > 1 ? `${names.slice(0, -1).join(', ')} et ${names[names.length - 1]}` : names[0]
  const verb = names.length > 1 ? 'chargent' : 'charge'
  return `Lecture en pause : ${list} ${verb} la vidéo. Elle reprendra toute seule.`
}
