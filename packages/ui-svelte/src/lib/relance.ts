export const DELAI_RELANCE = 10_000
const ECART_MIN = 1000

export function relancer(essai: () => unknown, delai = DELAI_RELANCE): () => void {
  let minuterie: ReturnType<typeof setTimeout> | undefined
  let debut = Date.now()
  let enCours = false
  let arrete = false

  const armer = (ms: number) => {
    clearTimeout(minuterie)
    minuterie = setTimeout(lancer, ms)
  }
  async function lancer() {
    if (enCours || arrete || document.hidden) return
    clearTimeout(minuterie)
    enCours = true
    debut = Date.now()
    await Promise.resolve().then(essai).catch(() => {})
    enCours = false
    if (!arrete) armer(Math.max(ECART_MIN, debut + delai - Date.now()))
  }
  const revenir = () => { if (Date.now() - debut > ECART_MIN) void lancer() }

  document.addEventListener('visibilitychange', revenir)
  window.addEventListener('focus', revenir)
  window.addEventListener('online', revenir)
  armer(delai)
  return () => {
    arrete = true
    clearTimeout(minuterie)
    document.removeEventListener('visibilitychange', revenir)
    window.removeEventListener('focus', revenir)
    window.removeEventListener('online', revenir)
  }
}
