import { describe, it, expect, vi } from 'vitest'
import { activerNotifications, aProposer, pushState, reporterNotifications, reproposerNotifications, setupNotifications } from './push'
import { prefs } from '../../../../socle/lib/prefs.svelte'
import { parseHash } from '../../../../socle/lib/route.svelte'

const base = { supported: true, subscribed: false, denied: false, serverOff: false }

describe('pushState', () => {
  it('actif seulement si abonné et rien ne bloque', () => {
    expect(pushState({ ...base, subscribed: true })).toBe('on')
    expect(pushState(base)).toBe('off')
  })
  it('un blocage l\'emporte sur l\'abonnement', () => {
    expect(pushState({ ...base, subscribed: true, denied: true })).toBe('denied')
    expect(pushState({ ...base, serverOff: true })).toBe('unavailable')
    expect(pushState({ ...base, supported: false, denied: true })).toBe('unsupported')
  })
})

describe('setupNotifications', () => {
  it('sans geste de l\'utilisateur, la permission n\'est pas demandée ni l\'option désactivée', async () => {
    const request = vi.fn()
    vi.stubGlobal('Notification', { permission: 'default', requestPermission: request })
    prefs.desktopNotifications = true
    prefs.notifAsked = false
    await setupNotifications()
    expect(request).not.toHaveBeenCalled()
    expect(prefs.desktopNotifications).toBe(true)
    expect(prefs.notifAsked).toBe(false)
    expect(aProposer()).toBe(true)
    document.dispatchEvent(new MouseEvent('click', { bubbles: true }))
    expect(request).not.toHaveBeenCalled()
    vi.unstubAllGlobals()
  })
  it('« Plus tard » revient une seule fois, au premier message privé', () => {
    vi.stubGlobal('Notification', { permission: 'default' })
    Object.assign(prefs, { desktopNotifications: true, notifAsked: false, notifReportee: '' })
    reporterNotifications()
    expect(aProposer()).toBe(false)
    reproposerNotifications()
    expect(aProposer()).toBe(true)
    reporterNotifications()
    reproposerNotifications()
    expect(aProposer()).toBe(false)
    vi.unstubAllGlobals()
  })
  it('un refus coupe l\'option et le dit à l\'appelant', async () => {
    vi.stubGlobal('Notification', { permission: 'default', requestPermission: async () => 'denied' })
    Object.assign(prefs, { desktopNotifications: true, notifAsked: false, notifReportee: '' })
    expect(await activerNotifications()).toBe(false)
    expect(prefs.desktopNotifications).toBe(false)
    vi.unstubAllGlobals()
  })
})

describe('adresse d\'une notification', () => {
  it('porte le message ciblé', () => {
    expect(parseHash('#/dm/d1/42')).toEqual({ name: 'dm', id: 'd1', messageId: '42' })
    expect(parseHash('#/s/s1/c2/42')).toEqual({ name: 'channel', serverId: 's1', channelId: 'c2', messageId: '42' })
    expect(parseHash('#/s/s1/c2')).toEqual({ name: 'channel', serverId: 's1', channelId: 'c2', messageId: undefined })
  })
})
