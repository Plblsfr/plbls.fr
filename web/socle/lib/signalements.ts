import type { ReportStatus } from '../../apps/estompe/lib/types'

export const SUPPRESSION_COMPTE = 'compte'
export const PERSONNE = 'personne'
export const DESCRIPTION_MAX = 4000
export const REPORT_CATEGORIES = [
  { id: '', label: 'Non précisée' }, { id: 'messages', label: 'Messages' }, { id: 'vocal', label: 'Vocal' }, { id: 'ecran', label: "Partage d'écran" },
  { id: 'notifications', label: 'Notifications' }, { id: 'autre', label: 'Autre' }, { id: 'interface', label: 'Idée de l’Atelier' }, { id: SUPPRESSION_COMPTE, label: 'Suppression de compte' }, { id: PERSONNE, label: 'Personne ou message' },
]
export const REPORT_PLATFORMS = [{ id: 'web', label: 'Web' }, { id: 'pwa', label: 'PWA' }, { id: 'desktop', label: 'Application PC' }, { id: 'android', label: 'Android' }]
export const REPORT_STATUS: Record<ReportStatus, string> = { new: 'Nouveau', in_progress: 'En cours', resolved: 'Résolu', rejected: 'Rejeté', duplicate: 'Doublon' }
export const label = (list: { id: string; label: string }[], id: string) => list.find((x) => x.id === id)?.label ?? (id || '—')
