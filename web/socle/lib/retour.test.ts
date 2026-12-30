import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fermableParRetour, issueRetour, retour, tiroirParRetour } from './retour'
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

  it('ouvre le tiroir de navigation fermé au lieu de naviguer', () => {
    expect(issueRetour({ ouvert: false, peutReculer: true, accueil: false, tiroir: 'ferme' })).toBe('menu')
    expect(issueRetour({ ouvert: true, peutReculer: true, accueil: false, tiroir: 'ferme' })).toBe('fermer')
  })

  it('quitte quand le tiroir de navigation est déjà ouvert', () => {
    expect(issueRetour({ ouvert: false, peutReculer: true, accueil: false, tiroir: 'ouvert' })).toBe('quitter')
  })
})

describe('retour', () => {
  const nettoyages: Array<() => void> = []
  const inscrire = (fermer: () => void) => nettoyages.push(fermableParRetour(fermer))

  beforeEach(() => router.remplacer('#/dm/42'))
  afterEach(() => {
    nettoyages.splice(0).forEach((n) => n())
    vi.restoreAllMocks()
    vi.unstubAllGlobals()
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

  describe('avec un tiroir de navigation', () => {
    const etat = { nav: false }
    const ecranEtroit = (etroit: boolean) => vi.stubGlobal('matchMedia', (q: string) => ({ matches: etroit && q === '(max-width: 900px)' }))
    beforeEach(() => {
      etat.nav = false
      nettoyages.push(tiroirParRetour({ ouvert: () => etat.nav, ouvrir: () => (etat.nav = true) }))
    })

    it("ouvre le tiroir sur écran étroit, puis laisse quitter", () => {
      ecranEtroit(true)
      const back = vi.spyOn(history, 'back').mockImplementation(() => {})
      expect(retour(true)).toBe('menu')
      expect(etat.nav).toBe(true)
      expect(retour(true)).toBe('quitter')
      expect(back).not.toHaveBeenCalled()
    })

    it("ferme d'abord ce qui est ouvert par-dessus", () => {
      ecranEtroit(true)
      const fermer = vi.fn()
      inscrire(fermer)
      expect(retour(true)).toBe('fermer')
      expect(fermer).toHaveBeenCalledOnce()
      expect(etat.nav).toBe(false)
    })

    it("navigue comme avant quand le tiroir n'est pas affiché", () => {
      ecranEtroit(false)
      const back = vi.spyOn(history, 'back').mockImplementation(() => {})
      expect(retour(true)).toBe('precedent')
      expect(back).toHaveBeenCalledOnce()
      expect(etat.nav).toBe(false)
    })

    it('ne compte plus un tiroir désinscrit', () => {
      ecranEtroit(true)
      nettoyages.splice(0).forEach((n) => n())
      expect(retour(false)).toBe('accueil')
      expect(etat.nav).toBe(false)
    })
  })
})
