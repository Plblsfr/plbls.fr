const pile: Array<() => void> = []

export function fermableParRetour(fermer: () => void): () => void {
  const entree = () => fermer()
  pile.push(entree)
  return () => {
    const i = pile.lastIndexOf(entree)
    if (i >= 0) pile.splice(i, 1)
  }
}

export function fermerDerniere(): boolean {
  const derniere = pile.at(-1)
  if (!derniere) return false
  derniere()
  return true
}
