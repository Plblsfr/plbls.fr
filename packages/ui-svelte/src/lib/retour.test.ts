import { describe, expect, it, vi } from 'vitest'
import { fermableParRetour, fermerDerniere, fermerOuvertes, nombreOuvertes, surOuvertes } from './retour'

describe('geste retour', () => {
  it('ferme la dernière surcouche inscrite, puis plus rien une fois retirées', () => {
    const a = vi.fn()
    const b = vi.fn()
    const retirerA = fermableParRetour(a)
    const retirerB = fermableParRetour(b)
    expect(fermerDerniere()).toBe(true)
    expect(b).toHaveBeenCalledOnce()
    expect(a).not.toHaveBeenCalled()
    retirerB()
    retirerA()
    expect(fermerDerniere()).toBe(false)
  })

  it('prévient à chaque ouverture et à chaque fermeture', () => {
    const vu: number[] = []
    const cesser = surOuvertes(() => vu.push(nombreOuvertes()))
    const a = fermableParRetour(() => {})
    const b = fermableParRetour(() => {})
    a()
    a()
    b()
    cesser()
    fermableParRetour(() => {})()
    expect(vu).toEqual([1, 2, 1, 0])
  })

  it('ferme ce qui était ouvert avant un changement de page, sauf ce qui est déjà parti ou arrivé depuis', () => {
    const fermes: string[] = []
    const inscrire = (nom: string) => { const retirer = fermableParRetour(() => { fermes.push(nom); retirer() }); return retirer }
    inscrire('recherche')
    const partie = inscrire('photo')
    inscrire('question')
    const fermer = fermerOuvertes()
    partie()
    const nouvelle = inscrire('nouvelle')
    fermer()
    expect(fermes).toEqual(['question', 'recherche'])
    nouvelle()
  })
})
