import type { IconName } from '@plbls/ui-svelte'
import { aTraiter } from './atraiter.svelte'
import { config } from './config'
import { app } from './store.svelte'
import { platform } from './platform'
import { hrefs, nomDeRoute, type Route } from './route.svelte'
import { servicesInscrits } from '../socle/registre'
import { sablier } from '../sections/sablier/sablier.svelte'
import { voyagesActifs } from '../sections/escale/voyages.svelte'

export type ServiceNav = { id: string; href: string; label: string; titre: string; nom: string; quoi?: string; icon: IconName; actif: boolean; pastille?: string; nombre?: number; mots?: string; externe?: boolean }

const MESSAGERIE: Route['name'][] = ['home', 'dm', 'channel', 'join']

export const servicesNav = (route: Route): ServiceNav[] => [
  { id: 'estompe', href: hrefs.home(), label: 'Discussions', titre: 'Discussions', nom: 'Discussions', icon: 'estompe', actif: MESSAGERIE.includes(route.name) },
  ...(app.movies ? [{ id: 'films', href: hrefs.films(), label: 'Entracte', titre: 'Entracte · films et séries', nom: 'Entracte, films et séries', quoi: 'films', icon: 'entracte' as IconName, actif: route.name === 'films', nombre: aTraiter.films, mots: 'films séries cinéma regarder' }] : []),
  ...(app.stats ? [{ id: 'stats', href: hrefs.stats(), label: 'Stats', titre: 'Stats · temps de jeu', nom: 'Stats, temps de jeu', quoi: 'temps de jeu', icon: 'stats' as IconName, actif: route.name === 'stats', pastille: sablier.pastille ? 'Du nouveau dans Stats' : '', mots: 'jeux temps de jeu trophées récap' }] : []),
  ...(app.tirelire ? [{ id: 'tirelire', href: hrefs.tirelire(), label: 'Tirelire', titre: 'Tirelire · comptes', nom: 'Tirelire, comptes', quoi: 'budget', icon: 'comptes' as IconName, actif: route.name === 'tirelire', mots: 'budget argent comptes banque dépenses' }] : []),
  ...(app.griffon ? [{ id: 'griffon', href: hrefs.griffon(), label: 'Griffon', titre: 'Griffon · notes', nom: 'Griffon, notes', quoi: 'notes', icon: 'notes' as IconName, actif: route.name === 'griffon', mots: 'notes liste courses' }] : []),
  ...servicesInscrits().filter((s) => app.ouvert(s.id)).map((s) => ({ id: s.id, href: s.adresse, label: s.nom, titre: s.titre, nom: s.nomLong, quoi: s.quoi, icon: s.icone, actif: nomDeRoute(route) === s.id, mots: s.mots })),
  ...(voyagesActifs() ? [{ id: 'voyages', href: hrefs.voyages(), label: 'Voyages', titre: 'Voyages · itinéraires en voiture', nom: 'Voyages, itinéraires en voiture', quoi: 'trajets', icon: 'voyages' as IconName, actif: route.name === 'voyages', mots: 'trajet itinéraire route gps voiture' }] : []),
  ...platform.spaces.filter((s) => s.visible()).map((s) => ({ id: `space-${s.id}`, href: hrefs.space(s.id), label: s.title, titre: s.title, nom: s.title, icon: s.icon, actif: route.name === 'space' && route.space === s.id, pastille: s.pastille?.() })),
  ...(app.phase !== 'sections' && !config.copie ? [{ id: 'atelier', href: hrefs.atelier(), label: 'Atelier', titre: 'Atelier · proposer une modification', nom: 'Atelier, idées pour modifier Plbls', quoi: 'idées', icon: 'pinceau' as IconName, actif: route.name === 'atelier', mots: 'proposer une modification idée redessiner changer interface maquette dessin' }] : []),
  ...(app.isAdmin ? [{ id: 'admin', href: hrefs.admin(), label: 'Administration', titre: 'Administration de Plbls', nom: 'Administration de Plbls', quoi: 'Plbls', icon: 'cle' as IconName, actif: route.name === 'admin', mots: 'gérer serveurs badges' }] : []),
  ...(app.isAdmin && config.taniereUrl ? [{ id: 'taniere', href: config.taniereUrl, externe: true, label: 'Tanière', titre: 'Tanière · droits, signalements et machines', nom: 'Tanière, droits, signalements et machines, nouvel onglet', quoi: 'droits', icon: 'administration' as IconName, actif: false, nombre: aTraiter.taniere }] : []),
]

export const nomService = (s: ServiceNav) => (s.nombre ? `${s.nom}, ${s.nombre} à traiter` : s.pastille ? `${s.nom}, du nouveau` : s.nom)

const lieuDe = (route: Route) =>
  route.name === 'home' ? 'Accueil'
  : route.name === 'dm' ? app.nomDm(route.id)
  : route.name === 'channel' ? (app.channel(route.channelId ?? '')?.channel.name ?? app.servers.find((s) => s.id === route.serverId)?.name)
  : undefined

export const titrePage = (route: Route, mentions = 0) => {
  const lieu = lieuDe(route) ?? servicesNav(route).find((s) => s.actif)?.label
  return (mentions ? `(${mentions}) ` : '') + (lieu ? `${lieu} · Plbls` : 'Plbls')
}
