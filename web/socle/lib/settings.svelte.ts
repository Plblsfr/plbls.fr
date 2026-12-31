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
  { id: 'reports', label: 'Signalements' },
  { id: 'nouveautes', label: 'Nouveautés' },
  { id: 'debug', label: 'Avancé' },
] as const
export type SettingsTab = (typeof SETTINGS_TABS)[number]['id']

export const SETTINGS_ICONS: Record<SettingsTab, IconName> = {
  account: 'perso', notifications: 'cloche', voice: 'mic', sons: 'vol', appearance: 'soleil', app: 'telecharge', debug: 'bug', reports: 'drapeau', nouveautes: 'etincelle',
}

export const SETTINGS_INDEX: Record<SettingsTab, readonly string[]> = {
  account: ['Photo', 'Pseudo', 'Adresse e-mail', 'Mot de passe', 'Double authentification', 'Codes de secours', 'Clés d’accès', 'Ta photo sur chaque serveur', 'Personnes bloquées', 'Session', 'Se déconnecter', 'Supprimer mon compte'],
  notifications: ['Notifications sur cet appareil', 'Notification de test', 'Ne pas déranger', 'Couper toutes les notifications', 'Types de notifications', 'Messages privés', 'Mentions', 'Messages de salon',
    'Activité vocale', 'Contenu et son', "Afficher l'aperçu", "Son à la réception d'une notification", 'Par serveur et par salon', 'Régler un autre salon', 'Ne pas me prévenir quand on écrit à tout le monde'],
  voice: ['Micro et sortie', 'Micro', 'Sortie audio', 'Caméra', 'Volume du micro', 'Réduction de bruit', 'Activation du micro', 'Détection de voix', 'Parler en maintenant une touche', 'Tester mon micro',
    'Seuil de voix', "Caméra et partage d'écran", 'Ouvrir tout seul les partages d’écran', "Partager aussi le son de l'écran", 'Qualité de la caméra',
    'Arrière-plan de la caméra', 'Flou', "Incruster ma caméra dans mon partage d'écran", "Afficher ce que j'écoute", "Résolution du partage d'écran", 'Images par seconde du partage'],
  sons: ['Général', 'Sons du vocal', 'Soundboards des salons vocaux', 'Volume des sons', 'Mes actions', 'Le salon', 'Messages', 'Micro coupé', 'Micro réactivé', 'Casque coupé', 'Casque réactivé', 'Touche de parole enfoncée', 'Touche de parole relâchée', 'Je rejoins un salon', 'Je quitte le salon',
    "Quelqu'un arrive", "Quelqu'un part", "Un partage d'écran commence", 'Connexion perdue', 'Message ou mention reçus', 'Feutré', 'Classique', 'Mon fichier', 'Seulement mes actions', 'Aucun son quand mon statut est « Ne pas déranger »'],
  appearance: ['Thème', 'Système', 'Clair', 'Sépia', 'Sombre', 'Nuit', 'Noir pur', 'Navigation', 'Classique', 'Arbre', 'Espaces', 'Densité des messages', 'Confortable', 'Compacte', 'Aperçu des liens',
    'Transcrire automatiquement mes messages vocaux', 'Réduire les animations', 'Décor'],
  app: ['Mise à jour', 'Version installée', 'Télécharger', 'Windows', 'Android', 'Téléchargements', 'Demander où enregistrer chaque fichier', 'Dossier de téléchargement', 'Virage', 'GPS', 'Raccourcis du clavier'],
  debug: ['Codec vidéo', 'Journal technique', 'Copier', 'Exporter', 'Vider'],
  reports: ['Signaler un bug', 'Mes signalements'],
  nouveautes: ['Notes de version', 'Quoi de neuf', 'Améliorations', 'Corrections', 'Historique des mises à jour'],
}

const MOTS: Record<string, string> = {
  Photo: 'profil image avatar',
  'Journal technique': 'débogage debug logs',
  Pseudo: 'nom prénom surnom',
  'Adresse e-mail': 'email mail courriel',
  'Mot de passe': 'sécurité',
  'Double authentification': '2fa otp totp code sécurité',
  'Codes de secours': '2fa otp téléphone perdu récupération',
  'Clés d’accès': 'passkey empreinte visage sécurité',
  'Se déconnecter': 'déconnexion quitter',
  'Personnes bloquées': 'blocage débloquer ignorer',
  'Supprimer mon compte': 'suppression effacer données fermer',
  'Notifications sur cet appareil': 'push alertes',
  'Couper toutes les notifications': 'sourdine silence muet',
  'Micro coupé': 'sourdine muet',
  'Casque coupé': 'sourdine',
  'Parler en maintenant une touche': 'raccourci touche clavier push-to-talk',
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
