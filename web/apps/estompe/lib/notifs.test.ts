import { beforeEach, describe, expect, it, vi } from 'vitest'

const enregistrer = vi.hoisted(() => vi.fn(async () => {}))
vi.mock('./api', async (original) => {
  const vrai = await original<typeof import('./api')>()
  return { ...vrai, api: { ...vrai.api, setNotifySettings: enregistrer } }
})

import { choixNotifs, niveauNotifs } from './notifs'
import { app } from './store.svelte'
import { defaultNotifySettings } from './types'

const server = { id: 's1', name: 'Famille' }
beforeEach(() => {
  app.notifyLus = true
  app.notifySettings = defaultNotifySettings()
  app.servers = [server] as never
  app.details = { s1: { server, channels: [{ id: 'c1', name: 'general', kind: 'text' }], members: [] } } as never
})

describe('notifications d’une conversation', () => {
  it('un salon suit son serveur tant qu’il n’a pas son propre réglage', () => {
    expect(niveauNotifs('c:c1')).toBe('mentions')
    app.notifySettings.levels = { s1: 'none' }
    expect(niveauNotifs('c:c1')).toBe('none')
    app.notifySettings.levels = { s1: 'none', c1: 'all' }
    expect(niveauNotifs('c:c1')).toBe('all')
  })
  it('un message privé n’a que deux choix, et « Rien » se retient', async () => {
    const choix = choixNotifs('d:1')
    expect(choix.map((c) => [c.label, c.checked])).toEqual([['Tous les messages', true], ['Rien', false]])
    choix[1].run!()
    await vi.waitFor(() => expect(enregistrer).toHaveBeenCalled())
    expect(niveauNotifs('d:1')).toBe('none')
  })
})
