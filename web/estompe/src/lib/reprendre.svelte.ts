import type { IconName } from '@plbls/ui-svelte'
import { untrack } from 'svelte'
import { filmsApi } from './api'
import { hrefs } from './route.svelte'
import { app } from './store.svelte'
import { episodeLabel, remaining, type FilmItem } from '../sections/entracte/films'
import { voyagesApi, type VoyageResume } from '../sections/escale/api'
import type { Note } from '../sections/griffon/api'
import { griffon } from '../sections/griffon/griffon.svelte'
import { hrefNote } from '../sections/griffon/vues'
import { pelliculeApi, type Album } from '../sections/pellicule/api'

const JOUR = 86_400_000
const RECENT = 30 * JOUR
const PATIENCE = 1000

export interface Reprise { id: string; icone: IconName; titre: string; detail: string; href: string }

const minuit = (t: number) => new Date(t).setHours(0, 0, 0, 0)
const jourMois = new Intl.DateTimeFormat('fr-FR', { day: 'numeric', month: 'long' })
const jourEntier = new Intl.DateTimeFormat('fr-FR', { weekday: 'long', day: 'numeric', month: 'long' })
const recent = (iso: string, maintenant: number) => maintenant - Date.parse(iso) < RECENT

export function quandModifie(iso: string, maintenant: number): string {
  const jours = Math.round((minuit(maintenant) - minuit(Date.parse(iso))) / JOUR)
  return jours <= 0 ? 'aujourd’hui' : jours === 1 ? 'hier' : `le ${jourMois.format(new Date(iso))}`
}

export const repriseFilm = (f: FilmItem | undefined): Reprise | undefined =>
  f && { id: 'film', icone: 'entracte', titre: f.series_title ?? f.title, detail: [episodeLabel(f), f.progress ? remaining(f.progress) : ''].filter(Boolean).join(' · ') || 'À reprendre', href: hrefs.films('watch', f.id) }

export const repriseNote = (n: Note | undefined, maintenant: number): Reprise | undefined =>
  n && recent(n.updated_at, maintenant) ? { id: 'note', icone: 'notes', titre: n.title.trim() || 'Sans titre', detail: `Note modifiée ${quandModifie(n.updated_at, maintenant)}`, href: hrefNote(n.id) } : undefined

export function repriseVoyage(voyages: VoyageResume[], maintenant: number): Reprise | undefined {
  const prochain = voyages.filter((v) => v.depart_at && Date.parse(v.depart_at) >= minuit(maintenant)).sort((a, b) => Date.parse(a.depart_at!) - Date.parse(b.depart_at!))[0]
  return prochain && { id: 'voyage', icone: 'voyages', titre: prochain.titre, detail: `Départ ${jourEntier.format(new Date(prochain.depart_at!))}`, href: hrefs.voyages('v', prochain.id) }
}

export function repriseAlbum(albums: Album[], maintenant: number): Reprise | undefined {
  const dernier = albums.filter((a) => a.count > 0 && recent(a.updated_at, maintenant)).sort((a, b) => Date.parse(b.updated_at) - Date.parse(a.updated_at))[0]
  return dernier && { id: 'album', icone: 'pellicule', titre: dernier.name, detail: `Album, ${dernier.count} photo${dernier.count > 1 ? 's' : ''}`, href: hrefs.pellicule('album', dernier.id) }
}

class Reprendre {
  private film = $state.raw<Reprise>()
  private voyage = $state.raw<Reprise>()
  private album = $state.raw<Reprise>()
  private maintenant = $state(Date.now())
  private note = $derived(app.griffon ? repriseNote(griffon.recentes[0], this.maintenant) : undefined)
  pret = $state(false)
  elements = $derived([app.movies && this.film, this.note, app.escale && this.voyage, app.pellicule && this.album].filter((r): r is Reprise => !!r))

  private async lire() {
    const now = this.maintenant = Date.now()
    const sub = app.griffonMe?.sub
    await Promise.allSettled([
      app.movies && filmsApi.resume().then((r) => (this.film = repriseFilm(r.items[0]))),
      app.griffon && sub && griffon.ouvrir(sub),
      app.escale && voyagesApi.liste().then((l) => (this.voyage = repriseVoyage(l, now))),
      app.pellicule && pelliculeApi.albums().then((l) => (this.album = repriseAlbum(l, now))),
    ])
  }

  suivre = () => {
    $effect(() => {
      void [app.movies, app.griffonMe, app.escale, app.pellicule]
      if (Object.keys(app.attentes).length > Object.keys(app.pannes).length) return
      untrack(() => void this.lire().then(() => (this.pret = true)))
    })
    $effect(() => {
      const t = setTimeout(() => (this.pret = true), PATIENCE)
      return () => clearTimeout(t)
    })
  }
}

export const reprendre = new Reprendre()
