import type { IconName } from '@plbls/ui-svelte'

export type Onglet = [id: string, nom: string, vues?: [id: string, nom: string][]]
export interface Page { id: string; nom: string; icone: IconName; onglets?: Onglet[] }

export const MENU: { groupe: string; pages: Page[] }[] = [
  { groupe: '', pages: [
    { id: 'accueil', nom: 'Accueil', icone: 'maison' },
    { id: 'personnes', nom: 'Personnes', icone: 'gens', onglets: [['comptes', 'Comptes'], ['roles', 'Rôles'], ['retours', 'Retours']] },
    { id: 'medias', nom: 'Médias', icone: 'film', onglets: [
      ['demandes', 'Demandes'],
      ['catalogue', 'Catalogue', [['catalogue', 'Titres'], ['manquants', 'Manquants'], ['intros', 'Intros'], ['ecartes', 'Fichiers écartés']]],
      ['file', 'Téléchargements', [['file', 'Films et séries'], ['torrents', 'Tous les torrents']]],
      ['cross-seeds', 'Partage', [['cross-seeds', 'Cross-seeds'], ['depots', 'Dépôts'], ['fiche', 'Fiche technique']]],
      ['activite', 'Serveur', [['activite', 'Activité'], ['outils', 'Outils']]],
    ] },
  ] },
  { groupe: 'Les serveurs', pages: [
    { id: 'machines', nom: 'Machines', icone: 'boite', onglets: [['nas', 'NAS'], ['surveillances', 'Surveillances'], ['serveur', 'Serveur']] },
    { id: 'services', nom: 'Services', icone: 'grid', onglets: [['etat', 'État'], ['deploiement', 'Déploiement'], ['composes', 'Composes'], ['variables', 'Variables']] },
    { id: 'terminal', nom: 'Terminal', icone: 'codeligne' },
    { id: 'bases', nom: 'Bases de données', icone: 'tableau' },
    { id: 'securite', nom: 'Sécurité', icone: 'bouclier', onglets: [['etat', 'État'], ['journal', 'Journal'], ['bannies', 'Adresses bannies'], ['failles', 'Failles'], ['administration', 'Administration']] },
  ] },
  { groupe: 'Tanière', pages: [
    { id: 'reglages', nom: 'Réglages', icone: 'reglages', onglets: [['administrateurs', 'Administrateurs'], ['telephones', 'Téléphones'], ['composants', 'Composants']] },
  ] },
]

export const PAGES = MENU.flatMap((g) => g.pages)
export const pageDe = (id: string) => PAGES.find((p) => p.id === id) ?? PAGES[0]
export const familleDe = (p: Page, vue: string) => p.onglets?.find(([o, , vues]) => o === vue || vues?.some(([v]) => v === vue)) ?? p.onglets?.[0]
export const ongletDe = (p: Page, id: string) => (p.onglets?.some(([o, , vues]) => o === id || vues?.some(([v]) => v === id)) ? id : (p.onglets?.[0][0] ?? ''))
