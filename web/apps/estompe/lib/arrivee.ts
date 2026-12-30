import type { LienInvitation, Me } from './types'
import { pseudoPropose } from '../../../socle/lib/format'

export function codeInvitation(saisie: string): string {
  const m = /([A-Za-z0-9]{5}-[A-Za-z0-9]{5})\s*$/.exec(saisie.trim())
  return (m ? m[1] : saisie.trim()).toUpperCase()
}

export const LIEN_MORT = 'Ce lien ne marche plus. Demandes-en un nouveau à la personne qui te l\'a envoyé.'

export const phraseInvitation = (l: LienInvitation) => `${l.members} membre${l.members > 1 ? 's' : ''}, invité par ${l.invited_by}`

export const pseudoDuCompte = (me: Pick<Me, 'account_name'>) => pseudoPropose((me.account_name ?? '').split(/[@\s]/)[0])
