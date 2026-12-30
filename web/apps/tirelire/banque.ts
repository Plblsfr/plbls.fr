import type { Banque, EtatLiaison, Liaison } from './api'
import { iso } from './formats'

export const PREVENIR = 10 * 86_400_000

export interface EtatBanque { fini: boolean; liaison: Liaison; jour: string }

const jusqua = (l: Liaison) => l.accounts.map((c) => c.synced_through).filter((d): d is string => !!d).sort().at(-1) ?? (l.synced_at ?? l.valid_until).slice(0, 10)

export function etatBanque(liaisons: Liaison[], maintenant = Date.now()): EtatBanque | null {
  const vivante = (l: Liaison) => l.state === 'active' && Date.parse(l.valid_until) > maintenant
  const perdue = liaisons.find((l) => !vivante(l) && !liaisons.some((a) => a.bank === l.bank && vivante(a)))
  if (perdue) return { fini: true, liaison: perdue, jour: jusqua(perdue) }
  const bientot = liaisons.find((l) => vivante(l) && Date.parse(l.valid_until) - maintenant <= PREVENIR && !liaisons.some((a) => a.bank === l.bank && Date.parse(a.valid_until) - maintenant > PREVENIR && vivante(a)))
  return bientot ? { fini: false, liaison: bientot, jour: iso(new Date(bientot.valid_until)) } : null
}

export type PremiereLecture = 'en_cours' | 'prete' | 'ratee'

export function premiereLecture(liaisons: Liaison[]): PremiereLecture | null {
  if (!liaisons.length) return null
  if (liaisons.some((l) => l.state === 'active' && !l.synced_at && !l.error)) return 'en_cours'
  return liaisons.some((l) => !l.synced_at && l.error) ? 'ratee' : 'prete'
}

export type Retour = 'liee' | 'annulee' | 'expiree' | 'refus' | 'sans_compte' | 'erreur'

export const RETOURS: Record<Retour, { ok: boolean; texte: string }> = {
  liee: { ok: true, texte: 'Banque reliée.' },
  annulee: { ok: false, texte: 'Liaison annulée chez la banque.' },
  expiree: { ok: false, texte: 'Le lien vers la banque a expiré. Recommence la liaison.' },
  refus: { ok: false, texte: 'Liaison refusée : recommence depuis l’app, connecté à ton compte.' },
  sans_compte: { ok: false, texte: 'Ta banque n’a donné accès à aucun compte. Recommence en choisissant ton compte courant, ou importe un relevé PDF.' },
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

export const dansApp = (hote = location.hostname, protocole = location.protocol) => hote === 'tauri.localhost' || protocole === 'tauri:'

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
