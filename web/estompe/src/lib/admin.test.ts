import { describe, expect, it } from 'vitest'
import { adminSection, adminSections, autorise, rightsOf } from './admin'

describe("sections d'administration", () => {
  it('suivent les droits du compte', () => {
    expect(adminSections(['acces']).map((s) => s.id)).toEqual(['atraiter', 'acces'])
    expect(adminSections(['access']).map((s) => s.id)).toEqual([])
    expect(adminSections(['vigie']).map((s) => s.id)).toEqual(['atraiter', 'vigie'])
    expect(adminSections(['grenier']).map((s) => s.id)).toEqual(['atraiter', 'grenier'])
    expect(adminSections(['sentinelle']).map((s) => s.id)).toEqual(['atraiter', 'sentinelle'])
    const tout = adminSections(['admin', 'acces']).map((s) => s.id)
    expect(tout.slice(0, 4)).toEqual(['atraiter', 'reports', 'users', 'acces'])
    expect(tout.at(-1)).toBe('composants')
  })
  it('ne montrent plus les fichiers écartés du bloc films (administration d’Entracte)', () => {
    expect(adminSections(['admin']).some((s) => (s.id as string) === 'films')).toBe(false)
  })
  it('retombent sur la première section permise', () => {
    const seules = adminSections(['acces'])
    expect(adminSection('users', seules)).toBe(seules[1].id)
    expect(adminSection('users', seules, true)).toBe('atraiter')
    expect(adminSection(undefined, adminSections(['admin', 'acces']))).toBe('reports')
    expect(adminSection(undefined, adminSections(['admin', 'acces']), true)).toBe('atraiter')
    expect(adminSection('acces', adminSections(['admin', 'acces']))).toBe('acces')
    expect(adminSection('permissions', adminSections(['admin', 'acces']))).toBe('reports')
    expect(adminSection('users', [])).toBeUndefined()
  })
  it('se déduisent des anciens champs de /me', () => {
    expect(rightsOf({ activated: true, allowed: true, admin: true })).toEqual(['access', 'admin'])
    expect(rightsOf({ activated: false, allowed: false, rights: ['acces'] })).toEqual(['acces'])
  })

  it('filtre les sections selon les capacités fines et la section accès', () => {
    expect(adminSections(['acces']).map((s) => s.id)).toEqual(['atraiter', 'acces'])
    const caps = { 'estompe:admin.users': { allow: ['*'], deny: [] }, 'estompe:admin.badges': { allow: ['*'], deny: ['*'] } }
    expect(adminSections(['admin'], caps).map((s) => s.id)).toEqual(['atraiter', 'users'])
    expect(adminSections(['admin'], null).length).toBeGreaterThan(5)
  })

  it('ne montre le catalogue des composants qu’avec sa permission', () => {
    const avec = { 'estompe:admin.components': { allow: ['*'], deny: [] } }
    expect(adminSections(['admin'], avec).map((s) => s.id)).toEqual(['atraiter', 'composants'])
    expect(adminSections(['admin'], {}).some((s) => s.id === 'composants')).toBe(false)
    expect(adminSections(['acces'], avec).some((s) => s.id === 'composants')).toBe(false)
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
