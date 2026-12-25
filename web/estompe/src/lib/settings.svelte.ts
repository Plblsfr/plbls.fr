import type { IconName } from '@plbls/ui-svelte'
import type { SettingsPage } from './platform'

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
  account: ['Pseudo', 'Mot de passe', 'Adresse e-mail', 'Avatar', 'Photo de profil par serveur', 'Se déconnecter', 'Profil', 'Session'],
  notifications: ['Messages privés et mentions', 'Notification de test', 'Ne pas déranger', 'Types de notifications', 'Messages privés', 'Mentions', 'Messages de salon',
    'Activité vocale', 'Contenu et son', 'Aperçu des notifications', 'Son à la réception', 'Par serveur et par salon', 'Ignorer @everyone et @here', 'Push'],
  voice: ['Micro', 'Sortie audio', 'Caméra', 'Volume du micro', 'Réduction de bruit', 'Activation du micro', 'Détection de voix', 'Push-to-talk', 'Tester mon micro',
    'Seuil de voix', 'Regarder automatiquement les streams', "Son de l'écran", 'Qualité de la caméra', 'Codec vidéo',
    'Arrière-plan de la caméra', 'Flou', 'Incrustation caméra', "Afficher ce que j'écoute", "Résolution du partage d'écran", 'Images par seconde'],
  sons: ['Sons du vocal', 'Volume des sons', 'Micro coupé', 'Micro réactivé', 'Casque coupé', 'Casque réactivé', 'Push-to-talk', "Sons d'arrivée et de départ",
    "Quelqu'un arrive", "Quelqu'un part", "Partage d'écran", 'Connexion perdue', 'Son des messages', 'Feutré', 'Classique', 'Mon fichier', 'Seulement mes actions', 'Ne pas déranger'],
  appearance: ['Thème', 'Clair', 'Sombre', 'Densité des messages', 'Aperçu des liens', 'Transcrire automatiquement', 'Réduire les animations'],
  app: ['Mise à jour', 'Version installée', 'Télécharger', 'Windows', 'Android', 'Téléchargements', 'Demander où enregistrer', 'Dossier de téléchargement', 'Virage', 'GPS'],
  debug: ['Mode debug', 'Journal', 'Copier', 'Exporter', 'Vider'],
  reports: ['Signaler un bug', 'Mes signalements'],
  nouveautes: ['Notes de version', 'Quoi de neuf', 'Améliorations', 'Corrections', 'Historique des mises à jour'],
}

const plain = (s: string) => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase().trim()

export function searchSettings(query: string, pages: readonly SettingsPage[] = []): { id: string; label: string; hits: string[] }[] {
  const q = plain(query)
  const tabs = [...SETTINGS_TABS.map((t) => ({ id: t.id as string, label: t.label, index: SETTINGS_INDEX[t.id] })), ...pages]
  return tabs.flatMap((t) => {
    if (!q) return [{ id: t.id, label: t.label, hits: [] }]
    const hits = t.index.filter((s) => plain(s).includes(q))
    return plain(t.label).includes(q) || hits.length ? [{ id: t.id, label: t.label, hits }] : []
  })
}

/** `request` : onglet à ouvrir ; le Shell ouvre la fenêtre, qui le consomme. */
export const settingsNav = $state<{ request: string }>({ request: '' })
export const openSettings = (tab: SettingsTab | (string & {})) => { settingsNav.request = tab }
