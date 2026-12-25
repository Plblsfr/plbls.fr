const pile: Array<() => void> = []
const ecouteurs = new Set<() => void>()
const prevenir = () => { for (const f of ecouteurs) f() }

export function fermableParRetour(fermer: () => void): () => void {
  const entree = () => fermer()
  pile.push(entree)
  prevenir()
  return () => {
    const i = pile.lastIndexOf(entree)
    if (i < 0) return
    pile.splice(i, 1)
    prevenir()
  }
}

export function fermerDerniere(): boolean {
  const derniere = pile.at(-1)
  if (!derniere) return false
  derniere()
  return true
}

export const nombreOuvertes = () => pile.length

export function surOuvertes(f: () => void): () => void {
  ecouteurs.add(f)
  return () => { ecouteurs.delete(f) }
}

export function fermerOuvertes(): () => void {
  const avant = [...pile].reverse()
  return () => { for (const fermer of avant) if (pile.includes(fermer)) fermer() }
}
