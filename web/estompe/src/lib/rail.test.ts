import { describe, expect, it } from 'vitest'
import { basculerRail, contexteNav, RAIL_DEFAUT, railReplie } from './rail'

const tout = { films: true, musique: true, regie: true, stats: true, tirelire: true, admin: true }

describe('contexteNav', () => {
  it('range les services ouverts côté service', () => {
    for (const r of ['films', 'musique', 'regie', 'stats', 'tirelire', 'admin']) expect(contexteNav(r, tout)).toBe('service')
  })
  it('range messages, serveurs et espaces de plateforme côté messagerie', () => {
    for (const r of ['home', 'dm', 'channel', 'join', 'space']) expect(contexteNav(r, tout)).toBe('messagerie')
  })
  it('traite un service fermé comme la messagerie', () => {
    expect(contexteNav('films', { ...tout, films: false })).toBe('messagerie')
  })
})

describe('basculerRail', () => {
  it('déplie dans les services et replie dans la messagerie par défaut', () => {
    expect(RAIL_DEFAUT).toEqual({ service: false, messagerie: true })
  })
  it('ne change que le contexte demandé', () => {
    expect(basculerRail(RAIL_DEFAUT, 'messagerie')).toEqual({ service: false, messagerie: false })
    expect(basculerRail(RAIL_DEFAUT, 'service')).toEqual({ service: true, messagerie: true })
  })
})

describe('railReplie', () => {
  it('suit le choix enregistré pour le contexte sur grand écran', () => {
    expect(railReplie({ service: true, messagerie: false }, 'service', false)).toBe(true)
    expect(railReplie({ service: true, messagerie: false }, 'messagerie', false)).toBe(false)
  })
  it('replie dans la messagerie et déplie dans les services sur petit écran, quel que soit le choix', () => {
    expect(railReplie({ service: true, messagerie: false }, 'messagerie', true)).toBe(true)
    expect(railReplie({ service: true, messagerie: false }, 'service', true)).toBe(false)
  })
})
