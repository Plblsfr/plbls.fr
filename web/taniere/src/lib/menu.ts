import type { IconName } from '@plbls/ui-svelte'

export interface Page { id: string; nom: string; icone: IconName; onglets?: [string, string][] }

export const MENU: { groupe: string; pages: Page[] }[] = [
  { groupe: '', pages: [{ id: 'accueil', nom: 'Accueil', icone: 'maison' }] },
  { groupe: 'Les gens', pages: [
    { id: 'personnes', nom: 'Personnes', icone: 'gens' },
    { id: 'droits', nom: 'Droits', icone: 'cadenas' },
    { id: 'retours', nom: 'Retours', icone: 'drapeau' },
  ] },
  { groupe: 'Les médias', pages: [
    { id: 'medias', nom: 'Médias', icone: 'film', onglets: [['outils', 'Outils'], ['telechargements', 'Téléchargements'], ['cross-seeds', 'Cross-seeds'], ['depots', 'Dépôts'], ['fiche', 'Fiche technique']] },
  ] },
  { groupe: 'Les serveurs', pages: [
    { id: 'machines', nom: 'Machines', icone: 'boite', onglets: [['nas', 'NAS'], ['surveillances', 'Surveillances'], ['serveur', 'Serveur']] },
    { id: 'deploiement', nom: 'Déploiement', icone: 'envoie' },
    { id: 'services', nom: 'Services', icone: 'grid' },
    { id: 'variables', nom: 'Variables', icone: 'cle' },
    { id: 'terminal', nom: 'Terminal', icone: 'codeligne' },
    { id: 'bases', nom: 'Bases de données', icone: 'tableau' },
    { id: 'securite', nom: 'Sécurité', icone: 'bouclier' },
    { id: 'journal', nom: 'Journal', icone: 'list', onglets: [['services', 'Services'], ['administration', 'Administration']] },
  ] },
  { groupe: 'Tanière', pages: [
    { id: 'reglages', nom: 'Réglages', icone: 'reglages', onglets: [['administrateurs', 'Administrateurs'], ['telephones', 'Téléphones'], ['composants', 'Composants']] },
  ] },
]

export const PAGES = MENU.flatMap((g) => g.pages)
export const pageDe = (id: string) => PAGES.find((p) => p.id === id) ?? PAGES[0]
export const ongletDe = (p: Page, id: string) => (p.onglets?.find(([o]) => o === id) ?? p.onglets?.[0])?.[0] ?? ''

export interface LienPanneau { page: string; onglet?: string; nom: string; groupe?: string; compte?: boolean }
export const PANNEAUX: { id: string; nom: string; icone: IconName; liens: LienPanneau[] }[] = [
  { id: 'accueil', nom: 'Accueil', icone: 'maison', liens: [{ page: 'accueil', nom: 'Accueil' }] },
  { id: 'gens', nom: 'Gens', icone: 'gens', liens: [{ page: 'personnes', nom: 'Personnes', compte: true }, { page: 'droits', nom: 'Droits' }, { page: 'retours', nom: 'Retours', compte: true }] },
  { id: 'medias', nom: 'Médias', icone: 'film', liens: [{ page: 'medias', onglet: 'outils', nom: 'Outils' }, { page: 'medias', onglet: 'telechargements', nom: 'Téléchargements' }, { page: 'medias', onglet: 'cross-seeds', nom: 'Cross-seeds' }, { page: 'medias', onglet: 'depots', nom: 'Dépôts' }, { page: 'medias', onglet: 'fiche', nom: 'Fiche technique' }] },
  { id: 'serveurs', nom: 'Serveurs', icone: 'boite', liens: [
    { page: 'services', nom: 'Services', groupe: 'Applications' }, { page: 'deploiement', nom: 'Déploiement', groupe: 'Applications' }, { page: 'variables', nom: 'Variables', groupe: 'Applications' }, { page: 'bases', nom: 'Bases de données', groupe: 'Applications' },
    { page: 'machines', onglet: 'nas', nom: 'NAS', groupe: 'Machines' }, { page: 'machines', onglet: 'serveur', nom: 'Serveur', groupe: 'Machines' }, { page: 'terminal', nom: 'Terminal', groupe: 'Machines' },
    { page: 'machines', onglet: 'surveillances', nom: 'Surveillances', groupe: 'À l’œil', compte: true }, { page: 'securite', nom: 'Sécurité', groupe: 'À l’œil', compte: true }, { page: 'journal', onglet: 'services', nom: 'Journal des services', groupe: 'À l’œil' }, { page: 'journal', onglet: 'administration', nom: 'Journal des droits', groupe: 'À l’œil' },
  ] },
  { id: 'reglages', nom: 'Réglages', icone: 'reglages', liens: [{ page: 'reglages', onglet: 'administrateurs', nom: 'Administrateurs' }, { page: 'reglages', onglet: 'telephones', nom: 'Téléphones' }, { page: 'reglages', onglet: 'composants', nom: 'Composants' }] },
]
