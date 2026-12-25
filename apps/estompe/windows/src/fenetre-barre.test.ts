// @ts-expect-error pas de @types/node dans le projet : le test tourne sous Node via vitest
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'

const source = readFileSync('../../apps/estompe/windows/src/FenetreBarre.svelte', 'utf8')
const css = source.slice(source.indexOf('<style>'))
const entetes = (source.match(/const ENTETES = '([^']+)'/)?.[1] ?? '').split(',').map((s: string) => s.trim())

const regle = (selecteur: string, media?: string) => {
  const zone = media ? css.slice(css.indexOf(`@media (${media})`)) : css
  return zone.split('\n').find((l: string) => l.includes(`html[data-cadre='sans-cadre'] ${selecteur})`) && l.includes('padding'))
}

describe('barre de fenêtre sans cadre', () => {
  it.each([
    ['.ssp-top', undefined],
    ['.espaces-barre', undefined],
    ['.conn-banner', undefined],
    ['.p-top', undefined],
    ['.pel-vis-barre', undefined],
    ['.ssp-nav-h', 'max-width: 760px'],
    ['.p-nav-h', 'max-width: 700px'],
  ])('%s réserve la place des boutons de fenêtre', (selecteur, media) => {
    expect(regle(selecteur, media)).toContain('var(--cadre-boutons)')
  })

  it.each(['.pel-vis-barre', '.espaces-barre', '.p-top', '.p-nav-h', '.ssp-top', '.ssp-nav-h', '.conn-banner'])('%s permet de déplacer la fenêtre', (selecteur) => {
    expect(entetes).toContain(selecteur)
  })

  it('la fenêtre modale laisse libre la hauteur de la barre', () => {
    expect(regle('.plbls-modal__fond')).toContain('padding-top: max(20px, var(--cadre-h))')
  })

  it('la barre suit la hauteur de la barre des espaces et du bandeau de reconnexion', () => {
    expect(css).toMatch(/html:has\(\.app\[data-espaces\]\)[^\n]*\.barre-fenetre \{ height: 52px;/)
    expect(css).toMatch(/@media \(max-width: 900px\) \{\n[^\n]*\.app\[data-espaces\][^\n]*\.barre-fenetre \{ height: 48px; \}/)
    expect(css).toMatch(/\.conn-banner\)[^\n]*\.barre-fenetre \{ height: 32px;/)
  })

  it('l’en-tête de page laisse la place des boutons', () => {
    expect(regle('.entete')).toContain('var(--cadre-boutons)')
    expect(regle('.entete-bande', 'max-width: 720px')).toContain('var(--cadre-boutons)')
  })
})

describe('en-têtes qui ne touchent pas le haut de la fenêtre', () => {
  it('ne réservent plus la place des boutons en navigation Espaces ni sous le bandeau de reconnexion', () => {
    expect(css).toContain(".app[data-espaces] :is(.main-head, .entete, .entete-bande, .marge-tete, .p-top, .p-nav-h, .ssp-top, .ssp-nav-h)) { --cadre-boutons: 0px; }")
    expect(css).toContain(".main:has(> .conn-banner) :is(.main-head, .entete, .entete-bande, .p-top, .p-nav-h, .ssp-top, .ssp-nav-h)) { --cadre-boutons: 0px; }")
  })
})
