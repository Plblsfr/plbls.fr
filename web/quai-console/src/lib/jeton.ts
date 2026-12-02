export const CLE_JETON = 'quai-console-jeton'
export const PREFIXE_JETON = 'qc_'

const stockage = (): Storage | null => { try { return globalThis.sessionStorage ?? null } catch { return null } }

export function lireJeton(): string {
  try { return stockage()?.getItem(CLE_JETON) ?? '' } catch { return '' }
}

export function garderJeton(jeton: string) {
  try { if (jeton) stockage()?.setItem(CLE_JETON, jeton); else stockage()?.removeItem(CLE_JETON) } catch {}
}

export const oublierJeton = () => garderJeton('')

export function normaliserJeton(saisie: string): string | null {
  const j = saisie.trim().replace(/^Bearer\s+/i, '')
  return j.length > PREFIXE_JETON.length && j.startsWith(PREFIXE_JETON) && /^[A-Za-z0-9_-]+$/.test(j) ? j : null
}
