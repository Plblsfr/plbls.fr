import type { Message, ReportInput } from './types'
import { reportPlatform } from '../../../socle/lib/platform'
import { DESCRIPTION_MAX, PERSONNE } from '../../../socle/lib/signalements'

export type MessageSignale = Pick<Message, 'id' | 'content' | 'created_at' | 'attachments'> & { lieu: string }
export interface PersonneSignalee { id: string; pseudo: string; message?: MessageSignale }

export const signalerNav = $state<{ open: PersonneSignalee | null }>({ open: null })

export const MOTIFS = ['Harcèlement ou insultes', 'Haine ou menaces', 'Contenu sexuel', 'Arnaque ou spam', 'Mineur en danger', 'Autre']

export function signalement({ id, pseudo, message: m }: PersonneSignalee, motif: string, precisions: string): ReportInput {
  const fichiers = m?.attachments.map((a) => a.name).join(', ')
  const description = [
    `Motif : ${motif}`,
    precisions.trim(),
    m && `Message du ${new Date(m.created_at).toLocaleString('fr-FR')} (${m.lieu}) :\n${m.content || '(sans texte)'}`,
    fichiers && `Fichiers joints au message : ${fichiers}`,
  ].filter(Boolean).join('\n\n')
  return {
    service: 'estompe', category: PERSONNE, platform: reportPlatform(), logs: '',
    title: `${m ? 'Message de' : 'Personne'} ${pseudo} : ${motif}`,
    description: description.slice(0, DESCRIPTION_MAX),
    tech: { Personne: pseudo, Identifiant: id, ...(m ? { Message: m.id } : {}) },
  }
}
