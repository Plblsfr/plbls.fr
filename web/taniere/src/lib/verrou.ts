import { requestAt } from './api'

const CLE = 'taniere.activite'
const ECART = 5_000
const GESTES = ['pointerdown', 'pointermove', 'keydown', 'wheel'] as const

export interface Defi { passkey: (PublicKeyCredentialRequestOptionsJSON & { rpId: string }) | null; otp: boolean }

export const demanderDefi = () => requestAt<Defi>('', 'POST', '/api/verrou/defi')
export const ouvrirParCode = (current_password: string, otp: string) => requestAt<void>('', 'POST', '/api/verrou', { current_password, otp })

export const clePossible = (d: Defi) =>
  !!d.passkey && 'PublicKeyCredential' in window && 'parseRequestOptionsFromJSON' in PublicKeyCredential && `.${location.hostname}`.endsWith(`.${d.passkey.rpId}`)

export async function ouvrirParCle() {
  const { passkey } = await demanderDefi()
  const cle = (await navigator.credentials.get({ publicKey: PublicKeyCredential.parseRequestOptionsFromJSON(passkey!) })) as PublicKeyCredential
  const { clientDataJSON, authenticatorData, signature } = (cle.toJSON() as AuthenticationResponseJSON).response
  await requestAt<void>('', 'POST', '/api/verrou', { id: cle.id, client_data: clientDataJSON, authenticator_data: authenticatorData, signature })
}

export async function verrouiller() {
  await requestAt<void>('', 'DELETE', '/api/verrou', undefined, { discret: true }).catch(() => {})
  location.reload()
}

export function surveiller(minutes: number, fermer: () => void) {
  let vue = Date.now()
  let ferme = false
  const ecrire = () => { try { localStorage.setItem(CLE, String(vue)) } catch { return } }
  const derniere = () => { try { return Math.max(vue, Number(localStorage.getItem(CLE))) } catch { return vue } }
  const verifier = () => {
    if (!ferme && Date.now() - derniere() >= minutes * 60_000) { ferme = true; fermer() }
  }
  const noter = () => {
    verifier()
    if (ferme || Date.now() - vue < ECART) return
    vue = Date.now()
    ecrire()
  }
  ecrire()
  const t = setInterval(verifier, ECART)
  for (const g of GESTES) addEventListener(g, noter, { passive: true, capture: true })
  return () => { clearInterval(t); for (const g of GESTES) removeEventListener(g, noter, { capture: true }) }
}
