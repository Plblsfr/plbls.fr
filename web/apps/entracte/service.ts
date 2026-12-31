import { router } from '../../socle/lib/route.svelte'
import { CONTENUS_MAX, type Reprise, type ServiceInscrit } from '../../socle/registre'
import { serveurLibre } from '../../socle/lecture/serveur'
import { hrefFilms } from './adresses'
import { entracteApi, entracteOn, filmsApi } from './api'
import { rubriqueActive, rubriques, type EntracteMe } from './entracte'
import { entracte } from './entracte.svelte'
import FilmBadgeAnimee from './FilmBadgeAnimee.svelte'
import FilmBadgeLigne from './FilmBadgeLigne.svelte'
import { episodeLabel, remaining, type FilmItem } from './films'
import { films } from './films.svelte'

export const repriseFilm = (f: FilmItem | undefined): Reprise | undefined =>
  f && { id: 'film', icone: 'entracte', titre: f.series_title ?? f.title, detail: [episodeLabel(f), f.progress ? remaining(f.progress) : ''].filter(Boolean).join(' · ') || 'À reprendre', href: hrefFilms('watch', f.id) }

export const serviceEntracte: ServiceInscrit = {
  id: 'films',
  nom: 'Entracte',
  quoi: 'films',
  titre: 'Entracte · films et séries',
  nomLong: 'Entracte, films et séries',
  mots: 'films séries cinéma regarder',
  icone: 'entracte',
  adresse: hrefFilms(),
  configure: entracteOn,
  autonome: serveurLibre ? { connecte: () => !!entracte.moi } : undefined,
  moi: () => serveurLibre ? entracte.interroger() : entracteApi.me(),
  apresAcces(moi: EntracteMe | null) { entracte.moi = moi },
  veille: { demarrer: () => void entracte.start(), arreter: () => entracte.stop() },
  espace: () => serveurLibre ? import('./LecteurSpace.svelte') : import('./FilmsSpace.svelte'),
  onglets: (section) => serveurLibre && !entracte.moi ? [] : rubriques(entracte.moi?.permissions, films).map((l) => ({ href: hrefFilms(l.id), label: l.label, actif: rubriqueActive(l.id, section), compte: l.count, alerte: l.alerte })),
  reglages: [hrefFilms('reglages')],
  motsDesPages: {
    [hrefFilms('catalogue')]: 'parcourir découvrir genres résumé films séries demander',
    [hrefFilms('movies')]: 'cinéma',
    [hrefFilms('seen')]: 'déjà vus regardés',
    [hrefFilms('requests')]: 'demander un film une série',
    [hrefFilms('reglages')]: 'langue audio sous-titres français épisodes notifications',
  },
  contenus: {
    id: 'films', titre: 'Films et séries', icone: 'entracte',
    chercher: async (q) => serveurLibre && !entracte.moi ? [] : (await filmsApi.library({ q, limit: String(CONTENUS_MAX) })).items.map((f) => ({ id: f.id, titre: f.series_title ?? f.title, detail: [f.kind === 'movie' ? 'Film' : 'Série', f.year].filter(Boolean).join(' · '), ouvrir: () => router.go(hrefFilms('item', f.id)) })),
  },
  reprise: async () => serveurLibre && !entracte.moi ? undefined : repriseFilm((await filmsApi.resume()).items[0]),
  badges: { ouvert: () => !!entracte.moi, fiche: (titre) => hrefFilms('item', titre), Ligne: FilmBadgeLigne, Carte: FilmBadgeAnimee },
}
