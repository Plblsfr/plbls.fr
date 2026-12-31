import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { config } from '../../../socle/lib/config'
import { api } from './api'
import { actionsPersonne, blocages } from './blocages.svelte'
import { MOTIFS, signalement, signalerNav } from './signaler.svelte'
import { app } from './store.svelte'
import type { Message } from './types'

const message = (id: string, auteur: string): Message => ({ id, channel_id: 'c1', author: { id: auteur, pseudo: auteur }, content: 'coucou', attachments: [], reactions: [], created_at: '2026-12-31T10:00:00Z' } as unknown as Message)
const recevoir = (type: string, data: unknown) => (app as unknown as { handleEvent(e: unknown): void }).handleEvent({ type, data })

beforeEach(() => { app.meId = 'moi'; blocages.liste = {}; app.unread = {}; app.typing = {} })
afterEach(() => { vi.restoreAllMocks(); app.meId = ''; signalerNav.open = null })

it('ne compte plus les messages d’une personne bloquée et ignore sa saisie', () => {
  recevoir('blocked.updated', { user_id: 'max', pseudo: 'Max', blocked: true })
  recevoir('message.created', message('10', 'max'))
  recevoir('typing', { channel_id: 'c1', user_id: 'max', pseudo: 'Max' })
  expect(app.unread['c:c1']).toBeUndefined()
  expect(app.typing['c:c1']).toBeUndefined()
  recevoir('blocked.updated', { user_id: 'max', pseudo: '', blocked: false })
  recevoir('message.created', message('11', 'max'))
  expect(app.unread['c:c1']).toBe(1)
})

it('propose de signaler et de bloquer, jamais soi-même', async () => {
  vi.spyOn(config, 'taniereApiUrl', 'get').mockReturnValue('https://exemple.fr')
  const appel = vi.spyOn(api, 'unblockUser').mockResolvedValue(undefined)
  expect(actionsPersonne('moi', 'Moi', 'moi')).toEqual([])
  expect(actionsPersonne('max', 'Max', 'moi').map((a) => a.label)).toEqual(['Signaler', 'Bloquer Max'])
  blocages.liste = { max: 'Max' }
  const [signaler, debloquer] = actionsPersonne('max', 'Max', 'moi')
  signaler.run()
  expect(signalerNav.open).toMatchObject({ id: 'max', pseudo: 'Max' })
  expect(debloquer.label).toBe('Débloquer Max')
  await blocages.debloquer('max')
  expect(appel).toHaveBeenCalledWith('max')
  expect(blocages.a('max')).toBe(false)
})

it('joint le message signalé sans dépasser la limite du serveur', () => {
  const r = signalement({ id: 'max', pseudo: 'Max', message: { ...message('10', 'max'), content: 'x'.repeat(9000), lieu: 'salon « général »' } }, MOTIFS[0], ' Tous les jours ')
  expect(r.category).toBe('personne')
  expect(r.title).toBe('Message de Max : Harcèlement ou insultes')
  expect(r.description).toContain('Tous les jours\n\nMessage du')
  expect(r.description).toHaveLength(4000)
  expect(r.tech).toEqual({ Personne: 'Max', Identifiant: 'max', Message: '10' })
})
