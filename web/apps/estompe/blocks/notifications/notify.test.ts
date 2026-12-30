import { describe, it, expect, vi } from 'vitest'
import { showNotification } from './notify'
import { choixNotifs, choixNotifsServeur, reglerNiveau } from '../../lib/notifs'
import { app } from '../../lib/store.svelte'
import { copier } from '../../lib/serveurs'
import { prefs } from '../../../../socle/lib/prefs.svelte'

describe('showNotification', () => {
  const n = { title: 'alice', body: 'salut', tag: 'msg-1', url: '/#/dm/d1', conv: 'd:d1', msg: '1', kind: 'dm', silent: true } as const
  it('ouvre la conversation au clic, avec le lien du serveur sans « / » initial', () => {
    const made: { onclick?: () => void; close: () => void }[] = []
    vi.stubGlobal('Notification', Object.assign(function () { const w = { close: () => {} }; made.push(w); return w }, { permission: 'granted' }))
    prefs.desktopNotifications = true
    vi.spyOn(document, 'hasFocus').mockReturnValue(false)
    showNotification(n, false)
    expect(made).toHaveLength(1)
    made[0].onclick!()
    expect(location.hash).toBe('#/dm/d1')
    vi.restoreAllMocks()
    vi.unstubAllGlobals()
  })
  it('rien quand la conversation est affichée et la fenêtre active', () => {
    const made: unknown[] = []
    vi.stubGlobal('Notification', Object.assign(function () { made.push(1) }, { permission: 'granted' }))
    vi.spyOn(document, 'hasFocus').mockReturnValue(true)
    showNotification(n, true)
    expect(made).toHaveLength(0)
    vi.restoreAllMocks()
    vi.unstubAllGlobals()
  })
})

describe('niveau de notification depuis un menu', () => {
  it('coche le niveau actuel, « Comme le serveur » pour un salon sans réglage', () => {
    app.notifySettings = { ...app.notifySettings, levels: { s1: 'none' } }
    const coches = (items: ReturnType<typeof choixNotifs>) => items.map((i) => ('checked' in i && i.checked ? `[${'label' in i ? i.label : ''}]` : 'label' in i ? i.label : ''))
    expect(coches(choixNotifsServeur('s1', 'Amis'))).toEqual(['Tous les messages', 'Mentions seulement', '[Rien]'])
    expect(coches(choixNotifsServeur('s2', 'Autre'))).toEqual(['Tous les messages', '[Mentions seulement]', 'Rien'])
    expect(coches(choixNotifs('c:c1'))[0]).toBe('[Comme le serveur]')
  })
  it('retire le réglage propre quand on revient à « Comme le serveur »', async () => {
    app.notifyLus = true
    app.notifySettings = { ...app.notifySettings, levels: { c1: 'all', s1: 'none' } }
    const envoi = vi.spyOn(app, 'saveNotifySettings').mockResolvedValue()
    expect(await reglerNiveau('c1', '')).toBe(true)
    expect(envoi).toHaveBeenCalledWith({ levels: { s1: 'none' } })
    envoi.mockRejectedValue(new Error('non'))
    expect(await reglerNiveau('c1', 'all')).toBe(false)
    vi.restoreAllMocks()
  })
})

describe('copie d’un lien encore en préparation', () => {
  it('dit si le presse-papiers a accepté', async () => {
    const ecrit = vi.fn().mockResolvedValue(undefined)
    vi.stubGlobal('navigator', { clipboard: { writeText: ecrit } })
    expect(await copier(Promise.resolve('lien'))).toBe(true)
    expect(ecrit).toHaveBeenCalledWith('lien')
    ecrit.mockRejectedValue(new Error('refusé'))
    expect(await copier(Promise.resolve('lien'))).toBe(false)
    vi.unstubAllGlobals()
  })
})
