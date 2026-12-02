import { afterEach, describe, expect, it, vi } from 'vitest'
import { CLE_JETON, garderJeton, lireJeton, normaliserJeton, oublierJeton } from './jeton'

describe('console : jeton', () => {
  afterEach(() => { sessionStorage.clear(); vi.restoreAllMocks() })

  it('garde le jeton dans le sessionStorage de l’onglet et l’oublie', () => {
    expect(lireJeton()).toBe('')
    garderJeton('qc_abc')
    expect(sessionStorage.getItem(CLE_JETON)).toBe('qc_abc')
    expect(localStorage.getItem(CLE_JETON)).toBeNull()
    expect(lireJeton()).toBe('qc_abc')
    oublierJeton()
    expect(sessionStorage.getItem(CLE_JETON)).toBeNull()
    expect(lireJeton()).toBe('')
  })

  it('reste utilisable quand le stockage est refusé', () => {
    vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => { throw new DOMException('refusé', 'SecurityError') })
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => { throw new DOMException('refusé', 'SecurityError') })
    expect(lireJeton()).toBe('')
    expect(() => garderJeton('qc_abc')).not.toThrow()
  })

  it('accepte un jeton qc_ collé, avec espaces ou Bearer, et refuse le reste', () => {
    const j = `qc_${'a1'.repeat(32)}`
    expect(normaliserJeton(`  ${j}\n`)).toBe(j)
    expect(normaliserJeton(`Bearer ${j}`)).toBe(j)
    expect(normaliserJeton('qc_')).toBeNull()
    expect(normaliserJeton('abc')).toBeNull()
    expect(normaliserJeton('qc_a b')).toBeNull()
    expect(normaliserJeton('')).toBeNull()
  })
})
