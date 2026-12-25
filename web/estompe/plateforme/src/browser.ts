export const isStandalone = () => typeof matchMedia !== 'undefined' && matchMedia('(display-mode: standalone)').matches

export const installeur = (fichier: string) => `/updates/${fichier}?v=${encodeURIComponent(__APP_VERSION__)}`

export const appareil = (agent = navigator.userAgent, points = navigator.maxTouchPoints): 'android' | 'ios' | 'windows' | '' =>
  /Android/.test(agent) ? 'android' : /iPhone|iPad|iPod/.test(agent) || (/Macintosh/.test(agent) && points > 1) ? 'ios' : /Windows/.test(agent) ? 'windows' : ''

export async function ouvrirFichier(url: () => Promise<string | null>): Promise<boolean> {
  const onglet = window.open('', '_blank')
  if (!onglet) return false
  const adresse = await url()
  if (adresse) onglet.location.href = adresse
  else onglet.close()
  return !!adresse
}
