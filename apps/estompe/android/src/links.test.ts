import { describe, it, expect, vi } from 'vitest'
import { config } from '../../../../web/estompe/src/lib/config'
import { linkAction, openFromNotification } from './links'

describe('openFromNotification', () => {
  const open = (url: string) => {
    vi.stubGlobal('window', { EstompeNative: { takeOpenUrl: () => url } })
    return openFromNotification()
  }
  it('ouvre la conversation de la notification', () => {
    location.hash = ''
    expect(open('/#/dm/d1')).toBe(true)
    expect(location.hash).toBe('#/dm/d1')
    vi.unstubAllGlobals()
  })
  it('ignore une adresse qui n\'est pas interne', () => {
    location.hash = ''
    expect(open('https://exemple.fr/')).toBe(false)
    expect(location.hash).toBe('')
    vi.unstubAllGlobals()
  })
})


describe('linkAction', () => {
  it('ouvre un lien externe, mailto et tel dans le système', () => {
    expect(linkAction('https://example.org/a?b=1')).toEqual({ open: 'https://example.org/a?b=1' })
    expect(linkAction('mailto:a@b.fr')).toEqual({ open: 'mailto:a@b.fr' })
    expect(linkAction('tel:+33123456789')).toEqual({ open: 'tel:+33123456789' })
  })
  it('route un lien interne vers la vue de l\'app', () => {
    config.webUrl = 'https://plbls.fr'
    expect(linkAction('https://plbls.fr/#/dm/42')).toEqual({ hash: '#/dm/42' })
    expect(linkAction('https://autre.plbls.fr/#/dm/42')).toEqual({ open: 'https://autre.plbls.fr/#/dm/42' })
    config.webUrl = ''
  })
  it('route les liens de l\'interface (origine de la webview, ex. tauri.localhost) sans les ouvrir dehors', () => {
    expect(linkAction(`${location.origin}/#/s/1/c/2`)).toEqual({ hash: '#/s/1/c/2' })
  })
  it('refuse les schémas dangereux', () => {
    for (const h of ['http://example.org/', 'javascript:alert(1)', 'intent://x#Intent;end', 'file:///etc/passwd', 'nimporte quoi']) expect(linkAction(h)).toBeNull()
  })
})
