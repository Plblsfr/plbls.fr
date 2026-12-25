import type { IconName } from '@plbls/ui-svelte'
import type { SettingsPage } from './platform'
import { hrefs, router } from './route.svelte'

export const SETTINGS_TABS = [
  { id: 'account', label: 'Compte' },
  { id: 'notifications', label: 'Notifications' },
  { id: 'voice', label: 'Voix et vidéo' },
  { id: 'sons', label: 'Sons' },
  { id: 'appearance', label: 'Apparence' },
  { id: 'app', label: 'Application' },
  { id: 'debug', label: 'Débogage' },
  { id: 'reports', label: 'Signalements' },
  { id: 'nouveautes', label: 'Nouveautés' },
] as const
export type SettingsTab = (typeof SETTINGS_TABS)[number]['id']

export const SETTINGS_ICONS: Record<SettingsTab, IconName> = {
  account: 'perso', notifications: 'cloche', voice: 'mic', sons: 'vol', appearance: 'soleil', app: 'telecharge', debug: 'bug', reports: 'drapeau', nouveautes: 'etincelle',
}

export const SETTINGS_INDEX: Record<SettingsTab, readonly string[]> = {
  account: ['Avatar', 'Pseudo', 'Mot de passe et adresse e-mail', 'Photo de profil par serveur', 'Session', 'Se déconnecter'],
  notifications: ['Messages privés et mentions', 'Notification de test', 'Ne pas déranger', 'Couper toutes les notifications', 'Types de notifications', 'Messages privés', 'Mentions', 'Messages de salon',
    'Activité vocale', 'Contenu et son', "Afficher l'aperçu", "Son à la réception d'une notification", 'Par serveur et par salon', 'Régler un autre salon', 'Ignorer @everyone et @here sur ce serveur'],
  voice: ['Micro et sortie', 'Micro', 'Sortie audio', 'Caméra', 'Volume du micro', 'Réduction de bruit', 'Activation du micro', 'Détection de voix', 'Push-to-talk', 'Tester mon micro',
    'Seuil de voix', "Caméra et partage d'écran", 'Regarder automatiquement les streams', "Partager aussi le son de l'écran", 'Qualité de la caméra', 'Codec vidéo',
    'Arrière-plan de la caméra', 'Flou', "Incruster ma caméra dans mon partage d'écran", "Afficher ce que j'écoute", "Résolution du partage d'écran", 'Images par seconde du partage'],
  sons: ['Général', 'Sons du vocal', 'Volume des sons', 'Mes actions', 'Le salon', 'Messages', 'Micro coupé', 'Micro réactivé', 'Casque coupé', 'Casque réactivé', 'Push-to-talk : appui', 'Push-to-talk : relâché', 'Je rejoins un salon', 'Je quitte le salon',
    "Quelqu'un arrive", "Quelqu'un part", "Un partage d'écran commence", 'Connexion perdue', 'Message ou mention reçus', 'Feutré', 'Classique', 'Mon fichier', 'Seulement mes actions', 'Aucun son quand mon statut est « Ne pas déranger »'],
  appearance: ['Thème', 'Système', 'Clair', 'Sépia', 'Sombre', 'Nuit', 'Noir pur', 'Navigation', 'Classique', 'Espaces', 'Densité des messages', 'Confortable', 'Compacte', 'Aperçu des liens',
    'Transcrire automatiquement mes messages vocaux', 'Réduire les animations', 'Décor'],
  app: ['Mise à jour', 'Version installée', 'Télécharger', 'Windows', 'Android', 'Téléchargements', 'Demander où enregistrer chaque fichier', 'Dossier de téléchargement', 'Virage', 'GPS', 'Raccourcis du clavier'],
  debug: ['Mode debug', 'Journal', 'Copier', 'Exporter', 'Vider'],
  reports: ['Signaler un bug', 'Mes signalements'],
  nouveautes: ['Notes de version', 'Quoi de neuf', 'Améliorations', 'Corrections', 'Historique des mises à jour'],
}

const MOTS: Record<string, string> = {
  Avatar: 'photo profil image',
  Pseudo: 'nom prénom surnom',
  'Mot de passe et adresse e-mail': 'email mail courriel sécurité',
  'Se déconnecter': 'déconnexion quitter',
  'Messages privés et mentions': 'push alertes',
  'Couper toutes les notifications': 'sourdine silence muet',
  'Micro coupé': 'sourdine muet',
  'Casque coupé': 'sourdine',
  'Push-to-talk': 'raccourci touche clavier',
  'Arrière-plan de la caméra': 'fond',
  Thème: 'couleurs fond clair sombre noir',
  'Densité des messages': 'taille du texte compact',
  'Raccourcis du clavier': 'touches ctrl échap',
  'Noir pur': 'oled',
}

export const SANS_MESSAGERIE: readonly string[] = ['account', 'appearance', 'app']

const plain = (s: string) => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase().trim()

export function searchSettings(query: string, pages: readonly SettingsPage[] = [], plus: Partial<Record<SettingsTab, readonly string[]>> = {}): { id: string; label: string; hits: string[] }[] {
  const q = plain(query)
  const tabs = [...SETTINGS_TABS.map((t) => ({ id: t.id as string, label: t.label, index: [...SETTINGS_INDEX[t.id], ...(plus[t.id] ?? [])] })), ...pages]
  return tabs.flatMap((t) => {
    if (!q) return [{ id: t.id, label: t.label, hits: [] }]
    const titres = t.index.filter((s) => plain(s).includes(q))
    const hits = [...titres, ...t.index.filter((s) => !titres.includes(s) && plain(MOTS[s] ?? '').includes(q))]
    return plain(t.label).includes(q) || hits.length ? [{ id: t.id, label: t.label, hits }] : []
  })
}

export const openSettings = (tab?: SettingsTab | (string & {})) => router.go(hrefs.parametres(tab))
