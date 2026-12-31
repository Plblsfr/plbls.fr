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
    { id: 'entracte', nom: 'Entracte', icone: 'tele', onglets: [['demandes', 'Demandes'], ['telechargements', 'Téléchargements'], ['manquants', 'Manquants'], ['catalogue', 'Catalogue'], ['ecartes', 'Fichiers écartés'], ['intros', 'Intros'], ['activite', 'Activité']] },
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
