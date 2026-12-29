const CLE = 'taniere.connexion'
const DELAI = 30_000

export interface Refus { code: string; gateway: string; nom: string; plbls: string }

export function dejaTente(): boolean {
  try { return Date.now() - Number(sessionStorage.getItem(CLE) ?? 0) < DELAI } catch { return true }
}

export function seConnecter(gateway: string) {
  try { sessionStorage.setItem(CLE, String(Date.now())) } catch { return }
  location.href = `${gateway}/auth/login?redirect=${encodeURIComponent(location.href)}`
}

export function seDeconnecter(gateway: string, vers: string) {
  const f = document.createElement('form')
  f.method = 'post'
  f.action = `${gateway}/auth/logout?redirect=${encodeURIComponent(vers)}`
  document.body.append(f)
  f.submit()
}
