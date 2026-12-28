import type { IconName } from '@plbls/ui-svelte'

export interface Page { id: string; nom: string; icone: IconName; onglets?: [string, string][] }

export const MENU: { groupe: string; pages: Page[] }[] = [
  { groupe: '', pages: [{ id: 'accueil', nom: 'Accueil', icone: 'maison' }] },
  { groupe: 'Les gens', pages: [
    { id: 'personnes', nom: 'Personnes', icone: 'gens' },
    { id: 'droits', nom: 'Droits', icone: 'cadenas' },
    { id: 'retours', nom: 'Retours', icone: 'drapeau' },
  ] },
  { groupe: 'Plbls', pages: [
    { id: 'contenu', nom: 'Contenu', icone: 'etincelle', onglets: [['nouveautes', 'Nouveautés'], ['evenements', 'Évènements'], ['messages', 'Écrire aux gens'], ['serveurs', 'Serveurs'], ['badges', 'Badges'], ['trophees', 'Trophées'], ['statistiques', 'Statistiques']] },
    { id: 'medias', nom: 'Médias', icone: 'film', onglets: [['sante', 'Santé'], ['telechargements', 'Téléchargements'], ['depots', 'Dépôts'], ['fiche', 'Fiche technique']] },
  ] },
  { groupe: 'Les serveurs', pages: [
    { id: 'machines', nom: 'Machines', icone: 'boite', onglets: [['nas', 'NAS'], ['surveillances', 'Surveillances']] },
    { id: 'deploiement', nom: 'Déploiement', icone: 'envoie' },
    { id: 'securite', nom: 'Sécurité', icone: 'bouclier' },
    { id: 'journal', nom: 'Journal', icone: 'list', onglets: [['services', 'Services'], ['administration', 'Administration'], ['erreurs', 'Erreurs de Plbls']] },
  ] },
  { groupe: 'Tanière', pages: [
    { id: 'reglages', nom: 'Réglages', icone: 'reglages', onglets: [['limites', 'Limites'], ['administrateurs', 'Administrateurs'], ['configuration', 'Configuration'], ['composants', 'Composants']] },
  ] },
]

export const PAGES = MENU.flatMap((g) => g.pages)
export const pageDe = (id: string) => PAGES.find((p) => p.id === id) ?? PAGES[0]
export const ongletDe = (p: Page, id: string) => (p.onglets?.find(([o]) => o === id) ?? p.onglets?.[0])?.[0] ?? ''
