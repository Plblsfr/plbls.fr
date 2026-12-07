import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fermableParRetour, issueRetour, retour } from './retour'
import { router } from './route.svelte'

describe('issueRetour', () => {
  it('ferme ce qui est ouvert avant de naviguer', () => {
    expect(issueRetour({ ouvert: true, peutReculer: true, accueil: false })).toBe('fermer')
  })

  it("revient à l'écran précédent quand l'historique le permet", () => {
    expect(issueRetour({ ouvert: false, peutReculer: true, accueil: false })).toBe('precedent')
    expect(issueRetour({ ouvert: false, peutReculer: true, accueil: true })).toBe('precedent')
  })

  it("revient à l'accueil sans historique", () => {
    expect(issueRetour({ ouvert: false, peutReculer: false, accueil: false })).toBe('accueil')
  })

  it("ne quitte que depuis l'accueil, sans historique", () => {
    expect(issueRetour({ ouvert: false, peutReculer: false, accueil: true })).toBe('quitter')
  })
})

describe('retour', () => {
  const nettoyages: Array<() => void> = []
  const inscrire = (fermer: () => void) => nettoyages.push(fermableParRetour(fermer))

  beforeEach(() => router.remplacer('#/dm/42'))
  afterEach(() => {
    nettoyages.splice(0).forEach((n) => n())
    vi.restoreAllMocks()
    router.remplacer('#/')
  })

  it('ferme le dernier élément ouvert, puis le précédent', () => {
    const fermes: string[] = []
    inscrire(() => fermes.push('menu'))
    const desinscrire = fermableParRetour(() => fermes.push('modale'))
    expect(retour(true)).toBe('fermer')
    desinscrire()
    expect(retour(true)).toBe('fermer')
    expect(fermes).toEqual(['modale', 'menu'])
  })

  it("ne ferme plus un élément désinscrit et revient dans l'historique", () => {
    const back = vi.spyOn(history, 'back').mockImplementation(() => {})
    const fermer = vi.fn()
    fermableParRetour(fermer)()
    expect(retour(true)).toBe('precedent')
    expect(fermer).not.toHaveBeenCalled()
    expect(back).toHaveBeenCalledOnce()
  })

  it("revient à l'accueil sans historique, puis laisse quitter", () => {
    expect(retour(false)).toBe('accueil')
    expect(router.current.name).toBe('home')
    expect(location.hash).toBe('#/')
    expect(retour(false)).toBe('quitter')
  })
})
