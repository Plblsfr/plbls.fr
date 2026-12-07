import { describe, expect, it, vi } from 'vitest'
import { fermableParRetour, fermerDerniere } from './retour'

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
})
