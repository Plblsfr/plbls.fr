import { describe, expect, it } from 'vitest'
import type { AppVue, Explication, Regle, RegleSaisie, RegleVue } from './acces.svelte'
import { basculer, cocher, cocherService, donne, entreeDe, memesRegles, sourceDe } from './droits'

const P = 'tirelire:access'
const role = (effect: 'allow' | 'deny'): Regle => ({ rule_id: 'r', permission: P, resource: '*', effect, expires_at: null, source: { kind: 'role', role_id: '1', role: 'Famille', binding_id: 'b', group_id: null, group: null, scope_type: null, scope_id: null } })
const aLaMain = (effect: 'allow' | 'deny'): Regle => ({ ...role(effect), source: { kind: 'compte' } })
const e = (state: Explication['state'], ...rules: Regle[]): Explication => ({ permission: P, state, allow: [], deny: [], rules })
const mienne = (effect: 'allow' | 'deny') => [{ id: 'm1', permission: P, resource: '*', effect }] as RegleVue[]
const app = { key: 'tirelire', name: 'Tirelire', permissions: [{ name: 'tirelire:old', key: 'old', obsolete_at: '2026' }, { name: 'tirelire:share', key: 'share', obsolete_at: null }, { name: P, key: 'access', obsolete_at: null }] } as unknown as AppVue

describe('interrupteur d’un service', () => {
  it('ouvre par un droit à part quand aucun rôle ne le donne', () => expect(basculer(e('non_defini'), P, [], true)).toEqual({ supprimer: [], creer: 'allow', bloque: '' }))
  it('retire le refus à la main quand un rôle le donne déjà', () => expect(basculer(e('refuse', role('allow'), aLaMain('deny')), P, mienne('deny'), true)).toEqual({ supprimer: ['m1'], creer: null, bloque: '' }))
  it('dit ce qui bloque quand un rôle refuse', () => expect(basculer(e('refuse', role('deny')), P, [], true)).toEqual({ supprimer: [], creer: null, bloque: 'rôle Famille' }))
  it('ferme en retirant le droit à part, sans refus inutile', () => expect(basculer(e('autorise', aLaMain('allow')), P, mienne('allow'), false)).toEqual({ supprimer: ['m1'], creer: null, bloque: '' }))
  it('ferme par un refus quand un rôle le donne', () => expect(basculer(e('autorise', role('allow')), P, [], false)).toEqual({ supprimer: [], creer: 'deny', bloque: '' }))
  it('dit d’où vient l’accès', () => {
    expect(sourceDe(e('autorise', role('allow')))).toBe('Par le rôle Famille')
    expect(sourceDe(e('refuse', role('allow'), aLaMain('deny')))).toBe('Retiré à la main')
    expect(sourceDe(undefined)).toBe('Aucun rôle ne le donne')
  })
})

describe('ce que donne un rôle', () => {
  const precise: RegleSaisie = { permission: 'tirelire:share', resource: 'x', effect: 'allow' }
  const refus: RegleSaisie = { permission: 'tirelire:share', resource: '*', effect: 'deny' }
  it('entre par la permission d’accès', () => expect(entreeDe(app)?.name).toBe(P))
  it('garde les règles précises et les refus quand le service se ferme', () => {
    const ouvertes = cocherService([precise, refus], app, true)
    expect(donne(ouvertes, P)).toBe(true)
    expect(cocherService(ouvertes, app, false)).toEqual([precise, refus])
  })
  it('cocher un détail remplace son refus', () => expect(cocher([precise, refus], 'tirelire:share', true)).toEqual([precise, { ...refus, effect: 'allow' }]))
  it('compare sans tenir compte de l’ordre', () => {
    expect(memesRegles([precise, refus], [refus, precise])).toBe(true)
    expect(memesRegles([precise], [refus])).toBe(false)
  })
})
