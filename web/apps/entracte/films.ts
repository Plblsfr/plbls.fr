import { trackName, type FilmItem, type FilmProgress, type FilmTrack } from '../../socle/lecture/films'

export * from '../../socle/lecture/films'

export interface FilmReject { name: string; reason: string; seen_at: string }

export function shortDuration(sec: number): string {
  const min = Math.round(sec / 60)
  if (min < 60) return `${min} min`
  return `${Math.floor(min / 60)} h ${String(min % 60).padStart(2, '0')}`
}

export function remaining(p: FilmProgress): string {
  return `reste ${shortDuration(Math.max(0, p.duration - p.position))}`
}

export const percent = (p: FilmProgress | null) => (p && p.duration > 0 ? `${Math.min(100, (p.position / p.duration) * 100)}%` : '0%')

export function episodeLabel(i: Pick<FilmItem, 'season' | 'episode'>): string {
  return i.season != null && i.episode != null ? `S${i.season} É${i.episode}` : ''
}

export interface HistoryEntry { key: string; item: FilmItem; episodes: FilmItem[]; seen_at: string }
export interface HistoryDay { key: string; label: string; entries: HistoryEntry[] }

const dayKey = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`

export function dayLabel(day: Date, now: Date): string {
  const ecart = Math.round((new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime() - new Date(day.getFullYear(), day.getMonth(), day.getDate()).getTime()) / 86_400_000)
  if (ecart === 0) return 'Aujourd’hui'
  if (ecart === 1) return 'Hier'
  const texte = day.toLocaleDateString('fr-FR', { weekday: 'long', day: 'numeric', month: 'long', ...(day.getFullYear() === now.getFullYear() ? {} : { year: 'numeric' }) })
  return texte.charAt(0).toUpperCase() + texte.slice(1)
}

export function episodesLabel(episodes: Pick<FilmItem, 'season' | 'episode'>[]): string {
  const saisons = new Map<number, number[]>()
  for (const e of episodes) {
    if (e.season == null || e.episode == null) continue
    saisons.set(e.season, [...(saisons.get(e.season) ?? []), e.episode])
  }
  return [...saisons.entries()].sort((a, b) => a[0] - b[0]).map(([saison, numeros]) => {
    const tries = [...new Set(numeros)].sort((a, b) => a - b)
    const plages: string[] = []
    for (let i = 0; i < tries.length; i++) {
      let fin = i
      while (fin + 1 < tries.length && tries[fin + 1] === tries[fin] + 1) fin++
      plages.push(fin === i ? `É${tries[i]}` : fin === i + 1 ? `É${tries[i]}, É${tries[fin]}` : `É${tries[i]} à É${tries[fin]}`)
      i = fin
    }
    return `S${saison} ${plages.join(', ')}`
  }).join(' ; ')
}

export function historyDays(items: FilmItem[], now: Date): HistoryDay[] {
  const jours: HistoryDay[] = []
  const parCle = new Map<string, HistoryEntry>()
  for (const item of items) {
    if (!item.seen_at) continue
    const date = new Date(item.seen_at)
    if (Number.isNaN(date.getTime())) continue
    const cle = dayKey(date)
    let jour = jours.find((j) => j.key === cle)
    if (!jour) {
      jour = { key: cle, label: dayLabel(date, now), entries: [] }
      jours.push(jour)
    }
    const groupe = item.kind === 'episode' && item.series_id ? `${cle}:${item.series_id}` : `${cle}:${item.id}`
    const entree = parCle.get(groupe)
    if (entree) entree.episodes.push(item)
    else {
      const nouvelle = { key: groupe, item, episodes: [item], seen_at: item.seen_at }
      parCle.set(groupe, nouvelle)
      jour.entries.push(nouvelle)
    }
  }
  return jours
}

export function fullTitle(i: FilmItem): string {
  const ep = episodeLabel(i)
  return i.series_title && ep ? `${i.series_title} · ${ep}, ${i.title}` : i.title
}

export function resumeAt(i: Pick<FilmItem, 'progress'>): number {
  return i.progress && !i.progress.seen ? i.progress.position : 0
}

export function markedProgress(i: Pick<FilmItem, 'progress' | 'duration'>, seen: boolean): FilmProgress | null {
  return seen ? { position: i.progress?.position ?? 0, duration: i.progress?.duration ?? i.duration, seen } : null
}

export const resumeKey = (i: Pick<FilmItem, 'id' | 'series_id'>): string => i.series_id ?? i.id

export function pickEpisode(episodes: FilmItem[], reprise: FilmItem[] = []): FilmItem | undefined {
  const lisibles = episodes.filter((e) => e.available !== false)
  return lisibles.find((e) => reprise.some((r) => r.id === e.id)) ?? lisibles.find((e) => e.progress && !e.progress.seen && e.progress.position > 0) ?? lisibles.find((e) => !e.progress?.seen) ?? lisibles[0]
}

export const NEXT_COUNTDOWN = 10

export function episodeAfter(episodes: FilmItem[], id: string): FilmItem | undefined {
  const i = episodes.findIndex((e) => e.id === id)
  const fichier = episodes[i]?.file_id
  return i < 0 ? undefined : episodes.slice(i + 1).find((e) => e.available !== false && (!fichier || e.file_id !== fichier))
}

export function seasonAfter(seasons: FilmItem[], n: number): FilmItem | undefined {
  return seasons.filter((s) => s.season != null && s.season > n && s.available !== false).sort((x, y) => x.season! - y.season!)[0]
}

export function trackNames(tracks: FilmTrack[]): string[] {
  const bruts = tracks.map(trackName)
  const noms = bruts.map((n, i) => (tracks[i].format && bruts.filter((x) => x === n).length > 1 ? `${n} · ${tracks[i].format}` : n))
  return noms.map((n, i) => { const rang = noms.slice(0, i).filter((x) => x === n).length; return rang ? `${n} · ${rang + 1}` : n })
}

export const spokenTracks = (tracks: FilmTrack[]) => [...new Set(tracks.map((t) => { const n = trackName(t); return n.charAt(0).toLowerCase() + n.slice(1) }))].join(', ')

export const imageSubtitles = (n: number) => n > 1 ? `${n} pistes de sous-titres image non prises en charge` : `${n} piste de sous-titres image non prise en charge`

const REASONS: Record<string, string> = {
  extension_interdite: 'Extension interdite',
  double_extension: 'Deux extensions à la suite',
  conteneur_incoherent: 'Le contenu ne correspond pas à l’extension',
  sans_flux_video: 'Aucune image dans le fichier',
  nom_suspect: 'Nom suspect',
  serie_sans_tmdb: 'Série ignorée : aucun identifiant TMDB dans Sonarr',
}
export const reasonLabel = (code: string) => REASONS[code] ?? code

export function yearOptions(now: number): { value: string; label: string }[] {
  return [
    { value: '', label: 'Toutes' },
    { value: `2020-${Math.max(now, 2020)}`, label: '2020 et après' },
    { value: '2010-2019', label: '2010 à 2019' },
    { value: '2000-2009', label: '2000 à 2009' },
    { value: '1880-1999', label: 'Avant 2000' },
  ]
}
