import { describe, expect, it } from 'vitest'
import { LIENS_QUAI, SECTIONS_SERVICE } from '@plbls/quai-ui'
import { lien, lireHash, SECTIONS } from './route'

describe('console : routeur par hash', () => {
  it('lit chaque section de Quai', () => {
    expect(lireHash('')).toEqual({})
    expect(lireHash('#/')).toEqual({})
    expect(lireHash('#/service/estompe%20web')).toEqual({ section: 'service', id: 'estompe web' })
    expect(lireHash('#/service-nouveau')).toEqual({ section: 'service-nouveau' })
    expect(lireHash('#/service-modifier/web')).toEqual({ section: 'service-modifier', id: 'web' })
    expect(lireHash('#/coffre')).toEqual({ section: 'coffre' })
    expect(lireHash('#/coffre/_commun')).toEqual({ section: 'coffre', id: '_commun' })
    expect(lireHash('#/registre')).toEqual({ section: 'registre' })
    expect(lireHash('#/dns/plbls.fr')).toEqual({ section: 'dns', id: 'plbls.fr' })
    expect(lireHash('#/backups/reglages')).toEqual({ section: 'backups', id: 'reglages' })
    expect(lireHash('#/sondes/12')).toEqual({ section: 'sondes', id: '12' })
    expect(lireHash('#/alertes')).toEqual({ section: 'alertes' })
    expect(lireHash('#/journal')).toEqual({ section: 'journal' })
    expect(lireHash('#/mise-a-jour')).toEqual({ section: 'mise-a-jour' })
    expect(lireHash('#/import')).toEqual({ section: 'import' })
  })

  it('connaît chaque entrée du menu et chaque écran d’un service', () => {
    for (const l of LIENS_QUAI) if (l.id) expect(SECTIONS, l.id).toContain(l.id)
    for (const s of SECTIONS_SERVICE) expect(SECTIONS, s).toContain(s)
  })

  it('ramène à la vue d’ensemble ce qui n’est pas une section', () => {
    expect(lireHash('#/service')).toEqual({})
    expect(lireHash('#/service-modifier')).toEqual({})
    expect(lireHash('#/service-nouveau/x')).toEqual({ section: 'service-nouveau' })
    expect(lireHash('#/inconnue/x')).toEqual({})
    expect(lireHash('#/journal/7')).toEqual({ section: 'journal' })
    expect(lireHash('#/service/%E0%A4%A')).toEqual({ section: 'service', id: '%E0%A4%A' })
    expect(lireHash('#/alertes?x=1')).toEqual({ section: 'alertes' })
  })

  it('écrit des liens que le routeur relit', () => {
    expect(lien()).toBe('#/')
    expect(lien('coffre')).toBe('#/coffre')
    expect(lien('service', 'estompe web')).toBe('#/service/estompe%20web')
    expect(lien(undefined, 'x')).toBe('#/')
    for (const [s, id] of [['service', 'a/b'], ['service-modifier', 'web'], ['dns', 'plbls.fr'], ['backups', 'reglages'], ['sondes', '3']] as const) expect(lireHash(lien(s, id))).toEqual({ section: s, id })
  })
})
