import { describe, expect, it } from 'vitest'
import { lienOuvert } from './serveurs'

describe('lien d’invitation à réutiliser', () => {
  it('prend un lien sans fin ni limite, jamais un lien qui va s’éteindre', () => {
    const court = { code: 'a', expires_at: '2030-01-01T00:00:00Z' }
    const compte = { code: 'b', max_uses: 1 }
    const libre = { code: 'c', max_uses: null, expires_at: null }
    expect(lienOuvert([court, compte, libre])).toBe(libre)
    expect(lienOuvert([court, compte])).toBeUndefined()
  })
})
