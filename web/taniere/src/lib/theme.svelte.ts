const CLE = 'taniere.theme'
const sombre = () => matchMedia('(prefers-color-scheme: dark)').matches

function garde(): string {
  try { return localStorage.getItem(CLE) ?? 'auto' } catch { return 'auto' }
}

class Theme {
  sombre = $state(false)
  poser(choix: string) {
    document.documentElement.dataset.theme = choix
    this.sombre = choix === 'dark' || (choix === 'auto' && sombre())
  }
  basculer() {
    const choix = this.sombre ? 'light' : 'dark'
    this.poser(choix)
    try { localStorage.setItem(CLE, choix) } catch { return }
  }
}

export const theme = new Theme()
export const appliquerTheme = () => theme.poser(garde())
