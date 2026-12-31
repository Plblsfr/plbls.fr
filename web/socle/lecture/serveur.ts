import { config } from '../lib/config'

export interface Serveur { url: string; issuer: string }

export const serveurLibre = import.meta.env.VITE_ENTRACTE_LIBRE === 'oui'

const CLE = 'entracte.serveur'
const DELAI = 15_000

const origine = (u: string) => { try { return new URL(u).origin } catch { return '' } }
const https = (u: unknown): u is string => typeof u === 'string' && origine(u).startsWith('https://')

export const duCompte = (url: string) => !!origine(url) && origine(url) === origine(config.apiUrl)

export function lireServeur(): Serveur | null {
  try {
    const s = JSON.parse(localStorage.getItem(CLE) ?? 'null')
    return https(s?.url) && https(s?.issuer) ? { url: s.url, issuer: s.issuer } : null
  } catch { return null }
}

export const retenirServeur = (s: Serveur) => localStorage.setItem(CLE, JSON.stringify(s))
export const oublierServeur = () => localStorage.removeItem(CLE)

export function adresseServeur(saisie: string): string {
  const texte = saisie.trim()
  const brut = /^[a-z][a-z0-9+.-]*:\/\//i.test(texte) ? texte : `https://${texte}`
  if (!https(brut)) throw new Error('Cette adresse n’est pas valide. Elle commence par https://.')
  const u = new URL(brut)
  if (u.username || u.password || !u.hostname.includes('.')) throw new Error('Cette adresse n’est pas valide.')
  return `${u.origin}${u.pathname}`.replace(/\/+$/, '')
}

export async function trouverServeur(saisie: string): Promise<Serveur> {
  const url = adresseServeur(saisie)
  const r = await fetch(`${url}/connexion`, { credentials: 'omit', redirect: 'error', signal: AbortSignal.timeout(DELAI) })
    .catch(() => { throw new Error('Ce serveur ne répond pas. Vérifie l’adresse et ta connexion.') })
  const lu = r.ok ? await r.json().catch(() => null) : null
  if (!https(lu?.issuer)) throw new Error('Aucun serveur Entracte à cette adresse, ou sa version est trop ancienne.')
  const issuer = lu.issuer.replace(/\/+$/, '')
  if (!duCompte(url) && origine(issuer) === origine(config.keycloakIssuer)) throw new Error('Ce serveur demande un compte Plbls sans faire partie de Plbls. Par sécurité, l’appli refuse de s’y connecter.')
  return { url, issuer }
}
