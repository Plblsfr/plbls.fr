export const isStandalone = () => typeof matchMedia !== 'undefined' && matchMedia('(display-mode: standalone)').matches

export const installeur = (fichier: string) => `/updates/${fichier}?v=${encodeURIComponent(__APP_VERSION__)}`

export const appareil = (agent = navigator.userAgent, points = navigator.maxTouchPoints): 'android' | 'ios' | 'windows' | 'mac' | 'linux' | '' =>
  /Android/.test(agent) ? 'android' : /iPhone|iPad|iPod/.test(agent) || (/Macintosh/.test(agent) && points > 1) ? 'ios' : /Windows/.test(agent) ? 'windows' : /Macintosh/.test(agent) ? 'mac' : /Linux x86_64/.test(agent) ? 'linux' : ''

export const OUVERTURE_MAC = 'Pour macOS 14 ou plus. Glisse Plbls dans Applications et ouvre-la. macOS la bloque la première fois : va dans Réglages Système › Confidentialité et sécurité, puis clique sur « Ouvrir quand même ».'

export const OUVERTURE_LINUX = 'Pour Arch, Ubuntu, Fedora et les autres, en 64 bits. Rends le fichier exécutable (clic droit › Propriétés, ou chmod +x), puis ouvre-le : Plbls s’ajoute à ton menu et se met à jour toute seule.'

export async function ouvrirFichier(url: () => Promise<string | null>): Promise<boolean> {
  const onglet = window.open('', '_blank')
  if (!onglet) return false
  const adresse = await url()
  if (adresse) onglet.location.href = adresse
  else onglet.close()
  return !!adresse
}
