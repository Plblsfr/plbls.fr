import { describe, expect, it } from 'vitest'
import { platform } from './platform'
import { appareil, installeur } from '../../../socle/navigateur/browser'

describe('plateforme web', () => {
  it('se déclare « web » dans un onglet, « pwa » une fois installée', () => {
    expect(platform.id()).toBe('web')
    window.matchMedia = ((q: string) => ({ matches: q.includes('standalone') })) as typeof window.matchMedia
    expect(platform.id()).toBe('pwa')
    expect(platform.restoresLastView()).toBe(true)
  })
  it('n\'a ni connexion native, ni partage natif, ni espace dédié', () => {
    expect(platform.auth).toBeUndefined()
    expect(platform.capture).toBeUndefined()
    expect(platform.spaces).toEqual([])
    expect(platform.updates.installOnBlock).toBe(true)
  })
  it("ne propose un installeur que sur Android, Windows, Mac et Linux", () => {
    expect(appareil('Mozilla/5.0 (Windows NT 10.0; Win64; x64)', 0)).toBe('windows')
    expect(appareil('Mozilla/5.0 (Linux; Android 15; Pixel 8)', 5)).toBe('android')
    expect(appareil('Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)', 5)).toBe('ios')
    expect(appareil('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)', 5)).toBe('ios')
    expect(appareil('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)', 0)).toBe('mac')
    expect(appareil('Mozilla/5.0 (X11; Linux x86_64)', 0)).toBe('linux')
    expect(appareil('Mozilla/5.0 (X11; CrOS x86_64 14541.0.0)', 0)).toBe('')
  })
  it("donne une adresse d'installeur propre à chaque version, qu'aucun cache n'a pu garder", () => {
    expect(installeur('Estompe-setup.exe')).toBe(`/updates/Estompe-setup.exe?v=${__APP_VERSION__}`)
    expect(installeur('Estompe.apk')).toMatch(/^\/updates\/Estompe\.apk\?v=\d+\.\d+\.\d+$/)
  })
})
