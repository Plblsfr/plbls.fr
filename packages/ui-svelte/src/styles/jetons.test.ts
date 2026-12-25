import { describe, expect, it } from 'vitest'
import css from './jetons.css?raw'

const jetons = (theme: string) => {
  const valeurs = new Map<string, string>()
  for (const [, selecteur, corps] of css.matchAll(/([^{}]+)\{([^{}]*)\}/g))
    if (selecteur!.split(',').some((s) => s.trim() === `:root[data-theme='${theme}']`))
      for (const [, nom, valeur] of corps!.matchAll(/--([\w-]+):\s*(#[0-9a-f]{3,6})\b/g)) valeurs.set(nom!, valeur!)
  return valeurs
}

const clarte = (couleur: string) => {
  const hex = couleur.length === 4 ? couleur.replace(/[0-9a-f]/g, '$&$&') : couleur
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4))
  return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!
}

const contraste = (a: string, b: string) => {
  const [sombre, clair] = [clarte(a), clarte(b)].sort((x, y) => x - y)
  return (clair! + 0.05) / (sombre! + 0.05)
}

const FONDS = ['papier', 'papier-2', 'surface', 'surface-2']
const PAIRES = [
  ...['encre', 'encre-2', 'gris', 'gris-2', 'rose-texte', 'ok', 'attention', 'danger', 'info'].flatMap((texte) => FONDS.map((fond) => [texte, fond])),
  ...['ok', 'attention', 'danger', 'info'].map((ton) => [ton, `${ton}-fond`]),
  ...[1, 2, 3, 4, 5, 6].map((n) => [`av-${n}-t`, `av-${n}`]),
  ['encre', 'papier-3'], ['encre', 'rose'], ['encre', 'rose-doux'], ['rose-texte', 'rose-doux'], ['dock-texte', 'dock-fond'], ['sur-danger', 'danger'],
] as [string, string][]

describe('jetons', () => {
  it.each(['light', 'sepia', 'dark', 'oled', 'nuit'])('les textes du thème %s se lisent', (theme) => {
    const valeurs = jetons(theme)
    const couleur = (nom: string) => valeurs.get(nom) ?? valeurs.get('encre')!
    const illisibles = PAIRES.map(([t, f]) => [t, f, contraste(couleur(t), couleur(f))] as const).filter(([, , c]) => c < 4.5)
    expect(illisibles.map(([t, f, c]) => `${t} sur ${f} : ${c.toFixed(2)}`)).toEqual([])
  })
})
