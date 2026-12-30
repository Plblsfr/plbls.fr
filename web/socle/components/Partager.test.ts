import { fireEvent, render } from '@testing-library/svelte'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import '../../apps/estompe/messagerie'
import { api } from '../../apps/estompe/lib/api'
import { app } from '../../apps/estompe/lib/store.svelte'
import type { ServerDetail } from '../../apps/estompe/lib/types'
import { notify } from '../lib/ui'
import Partager from './Partager.svelte'

const serveur = { id: 's1', name: 'Amis', owner_id: 'moi', icon_version: 0 }
const props = (x = {}) => ({
  nom: 'Courses', explication: 'La note sera visible.', droits: [{ valeur: 'read', label: 'Peut lire' }, { valeur: 'write', label: 'Peut modifier' }],
  partages: [], contenu: 'le lien', partager: vi.fn(async () => ({ compte: 'kc-lea' }) as { erreur?: string; compte?: string }), retirer: vi.fn(async () => null), onclose: vi.fn(), ...x,
})

beforeEach(() => {
  app.meId = 'moi'
  app.servers = [serveur] as typeof app.servers
  app.details = { s1: { server: serveur, channels: [], permissions: [], roles: [], members: [
    { id: 'u-lea', pseudo: 'lea_m', nickname: 'Léa', sub: 'kc-lea', online: false }, { id: 'u-tom', pseudo: 'tom', sub: 'kc-tom', online: false },
  ] } as unknown as ServerDetail }
  vi.spyOn(api, 'openDM').mockResolvedValue({ id: 'd1', other: { id: 'u-lea', pseudo: 'lea_m' } } as Awaited<ReturnType<typeof api.openDM>>)
})
afterEach(() => { vi.restoreAllMocks(); app.dms = []; app.servers = []; app.details = {} })

it('partage avec un compte choisi par son nom, et le lui écrit', async () => {
  const envoi = vi.spyOn(api, 'sendDMMessage').mockResolvedValue({} as never)
  const p = props()
  const v = render(Partager, p)
  await fireEvent.input(v.getByRole('searchbox'), { target: { value: 'lea' } })
  await fireEvent.click(v.getByRole('option', { name: /Léa/ }))
  await fireEvent.click(v.getByRole('button', { name: 'Partager avec Léa' }))
  await v.findByText(/qui a reçu un message/)
  expect(p.partager).toHaveBeenCalledWith({ account: 'kc-lea', name: 'Léa' }, 'read')
  expect(envoi).toHaveBeenCalledWith('d1', 'le lien')
})

it('dit que le partage est fait même quand le message ne part pas', async () => {
  vi.spyOn(api, 'sendDMMessage').mockRejectedValue(new Error('coupé'))
  const v = render(Partager, props())
  await fireEvent.click(v.getByRole('option', { name: /Léa/ }))
  await fireEvent.click(v.getByRole('button', { name: 'Partager avec Léa' }))
  expect(await v.findByText(/n’a pas pu partir/)).toBeInTheDocument()
})

it('affiche le refus du serveur et n’écrit à personne', async () => {
  const envoi = vi.spyOn(api, 'sendDMMessage')
  const v = render(Partager, props({ partager: vi.fn(async () => ({ erreur: 'Cette personne n’a pas accès à Pellicule.' })) }))
  await fireEvent.click(v.getByRole('option', { name: /Léa/ }))
  await fireEvent.click(v.getByRole('button', { name: 'Partager avec Léa' }))
  expect(await v.findByText('Cette personne n’a pas accès à Pellicule.')).toBeInTheDocument()
  expect(envoi).not.toHaveBeenCalled()
})

it('ne repropose pas quelqu’un qui a déjà accès', () => {
  const v = render(Partager, props({ partages: [{ id: 'p1', account: 'kc-lea', name: 'Léa M.', email: 'Léa M.', role: 'read' }] }))
  expect(v.queryByRole('option', { name: /Léa/ })).toBeNull()
  expect(v.getByRole('option', { name: /tom/ })).toBeInTheDocument()
  expect(v.getByRole('button', { name: 'Retirer l’accès de Léa' })).toBeInTheDocument()
})

it('retirer un accès se rattrape avec les mêmes droits', async () => {
  const annulable = vi.spyOn(notify, 'annulable')
  const p = props({ partages: [{ id: 'p1', account: 'kc-lea', name: 'Léa', email: 'Léa', role: 'write' }] })
  const v = render(Partager, p)
  await fireEvent.click(v.getByRole('button', { name: 'Retirer l’accès de Léa' }))
  await vi.waitFor(() => expect(annulable).toHaveBeenCalledWith('Léa n’a plus accès.', expect.any(Function)))
  expect(p.retirer).toHaveBeenCalledWith('p1')
  await annulable.mock.calls[0][1]()
  expect(p.partager).toHaveBeenCalledWith({ account: 'kc-lea', name: 'Léa' }, 'write')
})
