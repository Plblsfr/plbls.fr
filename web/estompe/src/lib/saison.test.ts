import { beforeEach, describe, expect, it } from 'vitest'
import { decorEteint, memoriserDecor, saisonDu, surtitreDu } from './saison'

const jour = (m: number, j: number) => new Date(2026, m - 1, j, 12)

describe('saison', () => {
  beforeEach(() => localStorage.clear())

  it('couvre décembre et les six premiers jours de janvier', () => {
    expect(saisonDu(jour(11, 30))).toBeNull()
    expect(saisonDu(jour(12, 1))).toBe('noel')
    expect(saisonDu(jour(12, 31))).toBe('noel')
    expect(saisonDu(jour(1, 6))).toBe('noel')
    expect(saisonDu(jour(1, 7))).toBeNull()
  })

  it('compte les jours jusqu’à Noël puis change de surtitre', () => {
    expect(surtitreDu(jour(12, 7), 'noel')).toBe('J-18 · nuit de Noël')
    expect(surtitreDu(jour(12, 24), 'noel')).toBe('Veillée de Noël')
    expect(surtitreDu(jour(12, 25), 'noel')).toBe('Joyeux Noël')
    expect(surtitreDu(jour(12, 28), 'noel')).toBe("Nuit d'hiver")
    expect(surtitreDu(jour(1, 2), 'noel')).toBe('Bonne année · 2026')
    expect(surtitreDu(jour(12, 7), null)).toBe('plbls.fr · connexion')
  })

  it('retient le décor éteint', () => {
    expect(decorEteint()).toBe(false)
    memoriserDecor(false)
    expect(decorEteint()).toBe(true)
    memoriserDecor(true)
    expect(decorEteint()).toBe(false)
  })
})
