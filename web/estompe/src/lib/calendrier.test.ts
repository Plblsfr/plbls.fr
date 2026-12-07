import { describe, expect, it } from 'vitest'
import { arrondirMinute, composer, dansBornes, debutSemaine, decalerJour, decalerMois, grilleMois, libelleValeur, lireHeure, lireJour, minutesProposees, placerSous } from './calendrier'

describe('calendrier', () => {
  it('commence la grille un lundi et couvre six semaines', () => {
    const g = grilleMois(2026, 11)
    expect(g).toHaveLength(42)
    expect(g[0]).toEqual({ iso: '2026-11-30', jour: 30, horsMois: true })
    expect(g[1]).toEqual({ iso: '2026-12-01', jour: 1, horsMois: false })
    expect(g[31]).toEqual({ iso: '2026-12-31', jour: 31, horsMois: false })
    expect(g[41]).toEqual({ iso: '2027-01-10', jour: 10, horsMois: true })
  })

  it('ne décale pas un mois qui commence un lundi', () => {
    expect(grilleMois(2026, 5)[0].iso).toBe('2026-06-01')
  })

  it('lit les valeurs des champs natifs et refuse une date impossible', () => {
    expect(lireJour('2026-12-07T18:30')).toEqual({ a: 2026, m: 11, j: 7 })
    expect(lireJour('2026-02-30')).toBeNull()
    expect(lireJour('')).toBeNull()
    expect(lireHeure('2026-12-07T18:30')).toEqual({ h: 18, min: 30 })
    expect(lireHeure('07:05')).toEqual({ h: 7, min: 5 })
    expect(lireHeure('25:00')).toBeNull()
  })

  it('déplace les jours et les mois sans déborder', () => {
    expect(decalerJour('2026-12-31', 1)).toBe('2027-01-01')
    expect(decalerJour('2026-03-01', -7)).toBe('2026-02-22')
    expect(decalerMois('2026-01-31', 1)).toBe('2026-02-28')
    expect(decalerMois('2026-01-15', -1)).toBe('2025-12-15')
    expect(debutSemaine('2026-12-13')).toBe('2026-12-07')
    expect(debutSemaine('2026-12-07')).toBe('2026-12-07')
  })

  it('compose la valeur selon le type du champ', () => {
    expect(composer('date', '2026-12-07', '18:30')).toBe('2026-12-07')
    expect(composer('datetime-local', '2026-12-07', '18:30')).toBe('2026-12-07T18:30')
    expect(composer('datetime-local', '', '18:30')).toBe('')
    expect(composer('time', '2026-12-07', '18:30')).toBe('18:30')
  })

  it('écrit la valeur en français', () => {
    expect(libelleValeur('date', '2026-12-07')).toBe('lun. 7 déc. 2026')
    expect(libelleValeur('datetime-local', '2026-12-07T18:30')).toBe('lun. 7 déc. 2026 · 18:30')
    expect(libelleValeur('time', '07:30')).toBe('07:30')
    expect(libelleValeur('date', '')).toBe('')
  })

  it('respecte les bornes, même données avec une heure', () => {
    expect(dansBornes('2026-12-07', '2026-12-07T10:00', '2026-12-31')).toBe(true)
    expect(dansBornes('2026-12-06', '2026-12-07')).toBe(false)
    expect(dansBornes('2027-01-01', undefined, '2026-12-31')).toBe(false)
  })

  it('propose les minutes au pas choisi et garde la minute déjà saisie', () => {
    expect(minutesProposees(15)).toEqual([0, 15, 30, 45])
    expect(minutesProposees(15, 20)).toEqual([0, 15, 20, 30, 45])
    expect(arrondirMinute(52, 5)).toEqual({ min: 55, heureEnPlus: false })
    expect(arrondirMinute(58, 5)).toEqual({ min: 0, heureEnPlus: true })
  })

  it('ouvre sous le champ, au-dessus s’il manque de place, toujours dans la fenêtre', () => {
    expect(placerSous({ left: 10, top: 100, right: 210, bottom: 140 }, 300, 200, 1000, 800)).toEqual({ left: 10, top: 146, hauteurMax: null })
    expect(placerSous({ left: 900, top: 700, right: 980, bottom: 740 }, 300, 200, 1000, 800)).toEqual({ left: 692, top: 494, hauteurMax: null })
    expect(placerSous({ left: 10, top: 372, right: 210, bottom: 412 }, 300, 375, 1000, 700)).toEqual({ left: 10, top: 8, hauteurMax: 358 })
    expect(placerSous({ left: 10, top: 100, right: 210, bottom: 140 }, 300, 500, 1000, 400)).toEqual({ left: 10, top: 146, hauteurMax: 246 })
  })
})
