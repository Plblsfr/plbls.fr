import { describe, expect, it } from 'vitest'
import { autorise, rightsOf } from './admin'

describe('droits du compte', () => {
  it('se déduisent des anciens champs de /me', () => {
    expect(rightsOf({ activated: true, allowed: true, admin: true })).toEqual(['access', 'admin'])
    expect(rightsOf({ activated: false, allowed: false, rights: ['admin'] })).toEqual(['admin'])
  })

  it('applique la règle du refus qui l’emporte', () => {
    const caps = { 'estompe:vocal.screen': { allow: ['*'], deny: ['srv-1'] }, 'estompe:videos.use': { allow: ['lib'], deny: [] } }
    expect(autorise(caps, 'estompe:vocal.screen', 'srv-2')).toBe(true)
    expect(autorise(caps, 'estompe:vocal.screen', 'srv-1')).toBe(false)
    expect(autorise(caps, 'estompe:videos.use')).toBe(false)
    expect(autorise(caps, 'estompe:gifs.use')).toBe(false)
    expect(autorise(null, 'estompe:gifs.use')).toBe(true)
  })
})
