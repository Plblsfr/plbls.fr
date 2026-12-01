import type { Banque, EtatLiaison, Liaison } from './api'

export type Retour = 'liee' | 'annulee' | 'expiree' | 'refus' | 'sans_compte' | 'erreur'

export const RETOURS: Record<Retour, { ok: boolean; texte: string }> = {
  liee: { ok: true, texte: 'Banque reliée. La première synchronisation est en cours : tes opérations arrivent dans un instant.' },
  annulee: { ok: false, texte: 'Liaison annulée chez la banque.' },
  expiree: { ok: false, texte: 'Le lien vers la banque a expiré. Recommence la liaison.' },
  refus: { ok: false, texte: 'Liaison refusée : recommence depuis l’app, connecté à ton compte.' },
  sans_compte: { ok: false, texte: 'La banque n’a partagé aucun compte en euros. En mode restreint, seuls les comptes liés à l’application Enable Banking sont rendus.' },
  erreur: { ok: false, texte: 'La banque n’a pas validé la liaison. Réessaie plus tard.' },
}

export function retourDe(requete?: string): Retour | null {
  const v = new URLSearchParams(requete ?? '').get('banque')
  return v && v in RETOURS ? (v as Retour) : null
}

export const ETATS: Record<EtatLiaison, string> = { active: 'Active', expiree: 'Accès expiré', revoquee: 'Accès révoqué' }

export const ibanCourt = (iban: string) => (iban.length > 8 ? `${iban.slice(0, 4)} •••• ${iban.slice(-4)}` : iban)

const plie = (s: string) => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()

export function filtrer(banques: Banque[], texte: string): Banque[] {
  const t = plie(texte.trim())
  return t ? banques.filter((b) => plie(b.name).includes(t)) : banques
}

export const aReconnecter = (l: Liaison) => l.state !== 'active'

export const dansApp = (hote = location.hostname) => hote === 'tauri.localhost'

export function ouvrirLien(url: string, hote = location.hostname) {
  if (!dansApp(hote)) {
    location.assign(url)
    return
  }
  const a = document.createElement('a')
  a.href = url
  a.target = '_blank'
  a.rel = 'noopener noreferrer'
  document.body.append(a)
  a.click()
  a.remove()
}
