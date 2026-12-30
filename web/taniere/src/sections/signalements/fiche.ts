import { label, REPORT_CATEGORIES, REPORT_PLATFORMS, REPORT_STATUS, SUPPRESSION_COMPTE } from '$socle/lib/signalements'
import type { ReportStatus } from '$apps/estompe/lib/types'

export const annonceDe = (statut: ReportStatus, titre: string, categorie = '') => `${categorie === 'interface' ? 'Ton idée' : categorie === SUPPRESSION_COMPTE ? 'Ta demande' : 'Ton signalement'} « ${titre} » ${{
  new: 'est de nouveau à traiter.',
  in_progress: 'est pris en charge. Je te tiens au courant.',
  resolved: 'est résolu. Merci de ton aide !',
  rejected: 'est classé sans suite. Merci de l’avoir signalé.',
  duplicate: 'était déjà connu : il est suivi avec un autre. Merci !',
}[statut]}`

export function formatReport(r: { title: string; author?: string; created_at: string; category: string; platform: string; status: string; description?: string; tech?: Record<string, string>; logs?: string }): string {
  const tech = Object.entries(r.tech ?? {}).map(([k, v]) => `- ${k} : ${v}`).join('\n')
  return [`# ${r.title}`, `Signalé par ${r.author ?? '?'} le ${new Date(r.created_at).toLocaleString('fr-FR')} · ${label(REPORT_CATEGORIES, r.category)} · ${label(REPORT_PLATFORMS, r.platform)} · ${REPORT_STATUS[r.status as ReportStatus] ?? r.status}`,
    r.description ?? '', tech && `## Informations techniques\n${tech}`, r.logs && (r.category === 'interface' ? r.logs : `## Logs\n${r.logs}`)].filter(Boolean).join('\n\n')
}
