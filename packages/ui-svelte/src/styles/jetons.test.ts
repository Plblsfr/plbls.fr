import { describe, expect, it } from 'vitest'
import css from './jetons.css?raw'

const jetons = (theme: string) => {
  const valeurs = new Map<string, string>()
  for (const [, selecteur, corps] of css.matchAll(/([^{}]+)\{([^{}]*)\}/g))
    if (selecteur!.split(',').some((s) => s.trim() === `:root[data-theme='${theme}']`))
      for (const [, nom, valeur] of corps!.matchAll(/--([\w-]+):\s*(#[0-9a-f]{3,6}|[\d.]+(?=;))/g)) valeurs.set(nom!, valeur!)
  return valeurs
}

const lineaire = (couleur: string) => {
  const hex = couleur.length === 4 ? couleur.replace(/[0-9a-f]/g, '$&$&') : couleur
  return [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4))
}

const clarte = (couleur: string) => {
  const [r, g, b] = lineaire(couleur)
  return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!
}

const nomLisible = (couleur: string, min: number, max: number) => {
  const [r, g, b] = lineaire(couleur) as [number, number, number]
  const l = Math.cbrt(0.4122 * r + 0.5363 * g + 0.0514 * b), m = Math.cbrt(0.2119 * r + 0.6807 * g + 0.1074 * b), s = Math.cbrt(0.0883 * r + 0.2817 * g + 0.63 * b)
  const [L, A, B] = [0.2105 * l + 0.7936 * m - 0.0041 * s, 1.978 * l - 2.4286 * m + 0.4506 * s, 0.0259 * l + 0.7828 * m - 0.8087 * s]
  const clair = Math.min(max, Math.max(min, L))
  const [x, y, z] = [(clair + 0.3963 * A + 0.2158 * B) ** 3, (clair - 0.1056 * A - 0.0639 * B) ** 3, (clair - 0.0895 * A - 1.2915 * B) ** 3]
  const canal = (c: number) => Math.round(255 * (c <= 0.0031308 ? 12.92 * c : 1.055 * Math.min(1, c) ** (1 / 2.4) - 0.055)).toString(16).padStart(2, '0')
  return '#' + [4.0767 * x - 3.3077 * y + 0.231 * z, -1.2684 * x + 2.6098 * y - 0.3413 * z, -0.0042 * x - 0.7034 * y + 1.7076 * z].map((c) => canal(Math.max(0, c))).join('')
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
  ['encre', 'papier-3'], ['encre', 'rose'], ['encre', 'rose-doux'], ['rose-texte', 'rose-doux'], ['dock-texte', 'dock-fond'], ['sur-danger', 'danger'], ['sur-rose-fonce', 'rose-fonce'], ['encre', 'choisi'],
] as [string, string][]

describe('jetons', () => {
  it.each(['light', 'sepia', 'dark', 'oled', 'nuit'])('les textes du thème %s se lisent', (theme) => {
    const valeurs = jetons(theme)
    const couleur = (nom: string) => valeurs.get(nom) ?? valeurs.get('encre')!
    const illisibles = PAIRES.map(([t, f]) => [t, f, contraste(couleur(t), couleur(f))] as const).filter(([, , c]) => c < 4.5)
    expect(illisibles.map(([t, f, c]) => `${t} sur ${f} : ${c.toFixed(2)}`)).toEqual([])
  })

  it.each(['light', 'sepia', 'dark', 'oled', 'nuit'])('un nom dans la couleur de son rôle se lit dans le thème %s', (theme) => {
    const valeurs = jetons(theme)
    const crans = ['00', '55', 'aa', 'ff']
    const couleurs = crans.flatMap((r) => crans.flatMap((g) => crans.map((b) => `#${r}${g}${b}`)))
    const illisibles = couleurs.flatMap((c) => [...FONDS, 'papier-3', 'rose-doux'].map((fond) => [c, fond, contraste(nomLisible(c, Number(valeurs.get('nom-min')), Number(valeurs.get('nom-max'))), valeurs.get(fond)!)] as const)).filter(([, , c]) => c < 4.5)
    expect(illisibles.map(([n, f, c]) => `${n} sur ${f} : ${c.toFixed(2)}`)).toEqual([])
  })

  it.each(['dark', 'oled', 'nuit'])('le choix pris se détache de sa barre dans le thème %s', (theme) => {
    const valeurs = jetons(theme)
    expect(contraste(valeurs.get('choisi')!, valeurs.get('papier-2')!)).toBeGreaterThan(1.3)
  })
})
