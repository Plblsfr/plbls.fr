import { untrack } from 'svelte'
import { filmsApi } from './api'
import { hrefs } from './route.svelte'
import { app } from './store.svelte'
import { episodeLabel, remaining, type FilmItem } from '../sections/entracte/films'
import { voyagesApi, type VoyageResume } from '../sections/escale/api'
import { servicesInscrits, type Reprise } from '../socle/registre'

const PATIENCE = 1000

const minuit = (t: number) => new Date(t).setHours(0, 0, 0, 0)
const jourEntier = new Intl.DateTimeFormat('fr-FR', { weekday: 'long', day: 'numeric', month: 'long' })

export const repriseFilm = (f: FilmItem | undefined): Reprise | undefined =>
  f && { id: 'film', icone: 'entracte', titre: f.series_title ?? f.title, detail: [episodeLabel(f), f.progress ? remaining(f.progress) : ''].filter(Boolean).join(' · ') || 'À reprendre', href: hrefs.films('watch', f.id) }

export function repriseVoyage(voyages: VoyageResume[], maintenant: number): Reprise | undefined {
  const prochain = voyages.filter((v) => v.depart_at && Date.parse(v.depart_at) >= minuit(maintenant)).sort((a, b) => Date.parse(a.depart_at!) - Date.parse(b.depart_at!))[0]
  return prochain && { id: 'voyage', icone: 'voyages', titre: prochain.titre, detail: `Départ ${jourEntier.format(new Date(prochain.depart_at!))}`, href: hrefs.voyages('v', prochain.id) }
}

class Reprendre {
  private film = $state.raw<Reprise>()
  private voyage = $state.raw<Reprise>()
  private inscrites = $state<Record<string, Reprise | undefined>>({})
  private maintenant = $state(Date.now())
  pret = $state(false)
  elements = $derived([app.movies && this.film, app.escale && this.voyage, ...servicesInscrits().map((s) => app.ouvert(s.id) && this.inscrites[s.id])].filter((r): r is Reprise => !!r))

  private async lire() {
    const now = this.maintenant = Date.now()
    await Promise.allSettled([
      app.movies && filmsApi.resume().then((r) => (this.film = repriseFilm(r.items[0]))),
      app.escale && voyagesApi.liste().then((l) => (this.voyage = repriseVoyage(l, now))),
      ...servicesInscrits().map((s) => app.ouvert(s.id) && s.reprise?.(now).then((r) => (this.inscrites[s.id] = r))),
    ])
  }

  suivre = () => {
    $effect(() => {
      void [app.movies, app.escale, ...servicesInscrits().map((s) => app.ouvert(s.id))]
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
