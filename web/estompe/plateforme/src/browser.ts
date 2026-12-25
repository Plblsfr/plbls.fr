/** Navigateur Android (hors app) : on y propose l'APK plutôt que l'installeur Windows. */
export const isAndroidBrowser = () => /Android/.test(navigator.userAgent)

export const isStandalone = () => typeof matchMedia !== 'undefined' && matchMedia('(display-mode: standalone)').matches

export const installeur = (fichier: string) => `/updates/${fichier}?v=${encodeURIComponent(__APP_VERSION__)}`

export async function ouvrirFichier(url: () => Promise<string | null>): Promise<boolean> {
  const onglet = window.open('', '_blank')
  if (!onglet) return false
  const adresse = await url()
  if (adresse) onglet.location.href = adresse
  else onglet.close()
  return !!adresse
}
