import type { IconName } from '@plbls/ui-svelte'
import { aTraiter } from './atraiter.svelte'
import { app } from './store.svelte'
import { platform } from './platform'
import { hrefs, type Route } from './route.svelte'
import { sablier } from '../sections/sablier/sablier.svelte'
import { voyagesActifs } from '../sections/escale/voyages.svelte'

export type ServiceNav = { id: string; href: string; label: string; titre: string; nom: string; icon: IconName; actif: boolean; pastille?: string; nombre?: number; mots?: string }

const MESSAGERIE: Route['name'][] = ['home', 'dm', 'channel', 'join']

export const servicesNav = (route: Route): ServiceNav[] => [
  { id: 'estompe', href: hrefs.home(), label: 'Estompe', titre: 'Estompe · discussions', nom: 'Estompe, discussions', icon: 'estompe', actif: MESSAGERIE.includes(route.name) },
  ...(app.movies ? [{ id: 'films', href: hrefs.films(), label: 'Entracte', titre: 'Entracte · films et séries', nom: 'Entracte, films et séries', icon: 'entracte' as IconName, actif: route.name === 'films', nombre: aTraiter.films, mots: 'films séries cinéma regarder' }] : []),
  ...(app.stats ? [{ id: 'stats', href: hrefs.stats(), label: 'Stats', titre: 'Stats', nom: 'Stats', icon: 'stats' as IconName, actif: route.name === 'stats', pastille: sablier.pastille ? 'Du nouveau dans Stats' : '', mots: 'jeux temps de jeu trophées récap' }] : []),
  ...(app.tirelire ? [{ id: 'tirelire', href: hrefs.tirelire(), label: 'Tirelire', titre: 'Tirelire · comptes', nom: 'Tirelire, comptes', icon: 'comptes' as IconName, actif: route.name === 'tirelire', mots: 'budget argent comptes banque dépenses' }] : []),
  ...(app.griffon ? [{ id: 'griffon', href: hrefs.griffon(), label: 'Griffon', titre: 'Griffon · notes', nom: 'Griffon, notes', icon: 'notes' as IconName, actif: route.name === 'griffon', mots: 'notes liste courses' }] : []),
  ...(app.pellicule ? [{ id: 'pellicule', href: hrefs.pellicule(), label: 'Pellicule', titre: 'Pellicule · photos', nom: 'Pellicule, photos', icon: 'pellicule' as IconName, actif: route.name === 'pellicule', mots: 'photos vidéos images' }] : []),
  ...(voyagesActifs() ? [{ id: 'voyages', href: hrefs.voyages(), label: 'Voyages', titre: 'Voyages · itinéraires en voiture', nom: 'Voyages, itinéraires en voiture', icon: 'voyages' as IconName, actif: route.name === 'voyages', mots: 'trajet itinéraire route gps voiture' }] : []),
  ...(app.regie ? [{ id: 'regie', href: hrefs.regie(), label: 'Régie', titre: 'Régie · administration des médias', nom: 'Régie, administration des médias', icon: 'regie' as IconName, actif: route.name === 'regie', nombre: aTraiter.regie, mots: 'téléchargements médias torrent' }] : []),
  ...platform.spaces.filter((s) => s.visible()).map((s) => ({ id: `space-${s.id}`, href: hrefs.space(s.id), label: s.title, titre: s.title, nom: s.title, icon: s.icon, actif: route.name === 'space' && route.space === s.id })),
  ...(app.adminSections.length ? [{ id: 'admin', href: hrefs.admin(aTraiter.lignes.length ? 'atraiter' : app.adminVue), label: 'Administration', titre: 'Administration d’Estompe', nom: 'Administration d\'Estompe', icon: 'administration' as IconName, actif: route.name === 'admin', nombre: aTraiter.administration, mots: 'gérer' }] : []),
]

export const nomService = (s: ServiceNav) => (s.nombre ? `${s.nom}, ${s.nombre} à traiter` : s.pastille ? `${s.nom}, du nouveau` : s.nom)

export const titrePage = (route: Route, mentions = 0) => {
  const actif = servicesNav(route).find((s) => s.actif)
  return (mentions ? `(${mentions}) ` : '') + (actif ? `${actif.label} · Plbls` : 'Plbls')
}
