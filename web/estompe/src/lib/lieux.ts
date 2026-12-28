import type { IconName } from '@plbls/ui-svelte'
import { ongletsService } from './ongletsservice'
import { platform } from './platform'
import { hrefs, type Route } from './route.svelte'
import { servicesNav } from './servicesnav'

export interface Lieu { href: string; label: string; detail: string; icone: IconName; mots: string; reglage: boolean }

const MOTS: Record<string, string> = {
  [hrefs.films('catalogue')]: 'parcourir découvrir genres résumé films séries demander',
  [hrefs.films('movies')]: 'cinéma',
  [hrefs.films('seen')]: 'déjà vus regardés',
  [hrefs.films('requests')]: 'demander un film une série',
  [hrefs.films('reglages')]: 'langue audio sous-titres français épisodes notifications',
  [hrefs.stats()]: 'temps actif cette semaine chiffres',
  [hrefs.stats('trophees')]: 'médailles collection',
  [hrefs.stats('recaps')]: 'bilan mois année',
  [hrefs.stats('partage')]: 'ce que je montre de mes stats confidentialité',
  [hrefs.tirelire('evolution')]: 'graphique historique',
  [hrefs.tirelire('abonnements')]: 'paiements réguliers prélèvements loyer',
  [hrefs.tirelire('import')]: 'relevé banque pdf',
  [hrefs.griffon('corbeille')]: 'supprimées',
  [hrefs.pellicule('personnes')]: 'visages gens',
  [hrefs.pellicule('carte')]: 'lieux endroits',
  [hrefs.pellicule('corbeille')]: 'supprimées',
  [hrefs.voyages('vehicules')]: 'mes véhicules voiture consommation',
  [hrefs.regie()]: 'santé indexeurs disques pannes',
  [hrefs.regie('deposits')]: 'partager un fichier',
  [hrefs.admin('atraiter')]: 'demandes en attente',
  [hrefs.admin('users')]: 'comptes gens suspendre',
  [hrefs.admin('bot')]: 'message à tout le monde bot annonce',
  [hrefs.admin('logs')]: 'logs erreurs actions',
  [hrefs.admin('acces')]: 'rôles droits permissions suspendre',
  [hrefs.admin('vigie')]: 'pannes alertes',
  [hrefs.admin('sentinelle')]: 'sentinelle journaux logs erreurs anomalies attaque accès refusés services',
  [hrefs.admin('grenier')]: 'serveur stockage raspberry disques température onduleur',
  [hrefs.admin('reports')]: 'bugs',
}
const REGLAGES = [hrefs.films('reglages'), hrefs.stats('partage'), hrefs.voyages('vehicules')]

export function lieux(): Lieu[] {
  const ici: Route = { name: 'home' }
  return servicesNav(ici).filter((s) => s.id !== 'estompe').flatMap((s): Lieu[] => {
    const espace = platform.spaces.find((e) => s.id === `space-${e.id}`)
    const pages = espace
      ? (espace.pages?.() ?? []).map((p) => ({ href: hrefs.space(espace.id, p.section), label: p.label, mots: p.mots ?? '', reglage: !!p.reglage }))
      : (ongletsService({ name: s.id } as Route)?.liens ?? []).filter((l) => l.groupe !== 'Ailleurs').map((l) => ({ href: l.href, label: l.label, mots: MOTS[l.href] ?? '', reglage: REGLAGES.includes(l.href) }))
    const accueil = pages.find((p) => p.href === s.href)
    return [
      { href: s.href, label: s.label, detail: 'Service', icone: s.icon, mots: [s.mots, accueil?.label, accueil?.mots, MOTS[s.href]].filter(Boolean).join(' '), reglage: false },
      ...pages.filter((p) => p !== accueil).map((p) => ({ ...p, detail: s.label, icone: s.icon })),
    ]
  })
}
