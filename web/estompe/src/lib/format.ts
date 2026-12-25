const timeFmt = new Intl.DateTimeFormat('fr-FR', { hour: '2-digit', minute: '2-digit' })
const dayFmt = new Intl.DateTimeFormat('fr-FR', { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' })

/** Compte système « Estompe » (migration 014) : seul bot, non usurpable (pseudo unique, id fixé en base). */
export const BOT_ID = '00000000-0000-0000-0000-000000000001'
export const NOM_BOT = 'Plbls'
export const isBot = (userId: string) => userId === BOT_ID

export const timeOf = (iso: string) => timeFmt.format(new Date(iso))
export const dayOf = (iso: string) => dayFmt.format(new Date(iso))
/** Clé de jour locale, pour les séparateurs. */
export const dayKey = (iso: string) => {
  const d = new Date(iso)
  return `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`
}

const LIGATURES: Record<string, string> = { œ: 'oe', Œ: 'Oe', æ: 'ae', Æ: 'Ae', ß: 'ss', ø: 'o', Ø: 'O', ł: 'l', Ł: 'L' }
export function pseudoPropose(brut: string): string {
  const p = brut.trim().replace(/[œŒæÆßøØłŁ]/g, (c) => LIGATURES[c]).normalize('NFD').replace(/\p{M}/gu, '')
    .replace(/\s+/g, '-').replace(/[^A-Za-z0-9_.-]/g, '').replace(/-{2,}/g, '-').slice(0, 20).replace(/^-|-$/g, '')
  return p.length >= 3 ? p : ''
}

export const initials = (pseudo: string) => pseudo.slice(0, 2).toUpperCase()

/** Un message prolonge le précédent s'il a le même auteur, le même jour, à moins de 5 minutes. */
export function continues(prev: { author: { id: string }; created_at: string } | undefined, m: { author: { id: string }; created_at: string }): boolean {
  if (!prev || prev.author.id !== m.author.id || dayKey(prev.created_at) !== dayKey(m.created_at)) return false
  return new Date(m.created_at).getTime() - new Date(prev.created_at).getTime() < 5 * 60_000
}

export const STATUS_LABEL = { off: 'Hors ligne', online: 'En ligne', idle: 'Absent', dnd: 'Ne pas déranger' } as const

/** Nombre affiché dans une pastille : plafonné à 99+. */
export const badge = (n: number) => (n > 99 ? '99+' : String(n))

/** Temps cumulé en vocal, à la minute près (« 3 h 05 », « 12 min »). */
export function formatVoiceTotal(sec: number): string {
  const m = Math.floor(sec / 60)
  return m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, '0')}`
}

/** Temps vocal d'un membre : cumulé (la session en cours avance depuis le dernier relevé `statsAt`) et durée de la session en cours (null hors vocal). */
export function voiceTimes(total: number | undefined, statsAt: number, since: number | null, now: number): { total: number; current: number | null } {
  const live = since === null ? 0 : Math.max(0, (now - Math.max(statsAt, since)) / 1000)
  return { total: (total ?? 0) + live, current: since === null ? null : Math.max(0, (now - since) / 1000) }
}

/** Depuis quand le salon est occupé : l'arrivée la plus ancienne, ou null si personne (ou heure inconnue). */
export function oldestSince(ps: { since?: string }[] | undefined): number | null {
  const t = (ps ?? []).map((p) => Date.parse(p.since ?? '')).filter((n) => !Number.isNaN(n))
  return t.length ? Math.min(...t) : null
}

const NOM_CLIP = /^(.+?)[ _](\d{4})-(\d\d)-(\d\d)[ _](\d\d)-(\d\d)-(\d\d)(.*?)(\.mp4)?$/i

export function lireNomClip(nom: string): { jeu: string; date: Date; suite: string } | null {
  const m = NOM_CLIP.exec(nom)
  if (!m) return null
  const [annee, mois, jour, heure, minute, seconde] = m.slice(2, 8).map(Number)
  return { jeu: m[1].replace(/_/g, ' '), date: new Date(annee, mois - 1, jour, heure, minute, seconde), suite: m[8] }
}

export const gameOfName = (name: string) => (/\.mp4$/i.test(name) && lireNomClip(name)?.jeu) || ''

export function phraseVocal(occupes: { nom: string; pseudos: string[] }[]): string {
  const salons = occupes.filter((o) => o.pseudos.length)
  if (!salons.length) return ''
  if (salons.length > 1) return `${salons.reduce((t, o) => t + o.pseudos.length, 0)} personnes en vocal`
  const { nom, pseudos } = salons[0]
  if (pseudos.length === 1) return `${pseudos[0]} est dans ${nom}`
  if (pseudos.length <= 3) return `${pseudos.slice(0, -1).join(', ')} et ${pseudos.at(-1)} sont dans ${nom}`
  return `${pseudos.length} personnes sont dans ${nom}`
}

export const enumerer = (noms: string[], max = 3) => {
  const vus = noms.length > max ? [...noms.slice(0, max - 1), `${noms.length - max + 1} autres`] : noms
  return vus.length > 1 ? `${vus.slice(0, -1).join(', ')} et ${vus.at(-1)}` : (vus[0] ?? '')
}
