import { describe, expect, it } from 'vitest'
import { echeance, libelleRaison, lireStatut, urlEstompe } from './statut'

describe('console : état d’ouverture', () => {
  it('lit la réponse de GET /console/status', () => {
    const s = lireStatut({ open: false, reason: 'connected', message: 'console fermée', forced_until: null, checked_at: '2026-12-02T10:00:00Z', gateway: true, aegis: true, token: true, estompe: 'https://estompe.plbls.fr' })
    expect(s).toEqual({ open: false, reason: 'connected', message: 'console fermée', forced_until: null, checked_at: '2026-12-02T10:00:00Z', gateway: true, aegis: true, token: true, estompe: 'https://estompe.plbls.fr' })
    expect(lireStatut(null)).toMatchObject({ open: false, reason: 'disabled', gateway: null, aegis: null, estompe: null })
  })

  it('ne garde que l’origine http(s) d’Estompe', () => {
    expect(urlEstompe('https://estompe.plbls.fr/')).toBe('https://estompe.plbls.fr')
    expect(urlEstompe('http://localhost:5173')).toBe('http://localhost:5173')
    for (const faux of [null, 42, '', 'javascript:alert(1)', 'https://estompe.plbls.fr/#/quai', 'estompe.plbls.fr']) expect(urlEstompe(faux)).toBeNull()
  })

  it('explique chaque raison, et garde le message de Quai pour une raison inconnue', () => {
    expect(libelleRaison({ reason: 'gateway_unreachable', message: '' })).toContain('gateway est injoignable')
    expect(libelleRaison({ reason: 'forced', message: '' })).toContain('quai console ouvrir')
    expect(libelleRaison({ reason: 'nouvelle', message: 'message de Quai' })).toBe('message de Quai')
  })

  it('donne l’échéance d’une ouverture forcée encore valable', () => {
    const maintenant = Date.parse('2026-12-02T10:00:00Z')
    expect(echeance({ forced_until: null }, maintenant)).toBeNull()
    expect(echeance({ forced_until: '2026-12-02T09:59:00Z' }, maintenant)).toBeNull()
    expect(echeance({ forced_until: '2026-12-02T10:30:00Z' }, maintenant)).toContain('encore 30 min')
    expect(echeance({ forced_until: '2026-12-02T11:05:00Z' }, maintenant)).toContain('encore 1 h 05')
    expect(echeance({ forced_until: '2026-12-02T12:00:00Z' }, maintenant)).toContain('encore 2 h)')
  })
})
