import { describe, expect, it } from 'vitest'
import { suitLeBas } from './defilement'

describe('suivi du bas des messages', () => {
  it('se décroche dès que l’utilisateur remonte, même de quelques pixels près du bas', () => {
    expect(suitLeBas(true, 1000, 960, 40)).toBe(false)
    expect(suitLeBas(true, 1000, 999.5, 3)).toBe(false)
  })
  it('reste accroché quand le contenu grandit sous la position sans défilement de l’utilisateur', () => {
    expect(suitLeBas(true, 1000, 1000, 3000)).toBe(true)
  })
  it('reste accroché quand la position recule parce que le contenu raccourcit en bas', () => {
    expect(suitLeBas(true, 1000, 900, 0)).toBe(true)
  })
  it('se raccroche en redescendant près du bas, pas en remontant', () => {
    expect(suitLeBas(false, 900, 960, 40)).toBe(true)
    expect(suitLeBas(false, 1000, 960, 40)).toBe(false)
    expect(suitLeBas(false, 500, 600, 400)).toBe(false)
  })
})

describe('recul de la position sans geste', () => {
  it('reste accroché quand la position recule parce que le contenu raccourcit pendant que la liste rétrécit (clavier)', () => {
    expect(suitLeBas(true, 5249, 5207, 339, false)).toBe(true)
  })
  it('se décroche quand le recul vient d’un geste', () => {
    expect(suitLeBas(true, 5249, 5207, 339, true)).toBe(false)
  })
  it('ne se raccroche pas loin du bas sans geste', () => {
    expect(suitLeBas(false, 5249, 5207, 339, false)).toBe(false)
  })
})
