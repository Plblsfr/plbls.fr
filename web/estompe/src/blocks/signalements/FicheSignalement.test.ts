import { fireEvent, render, screen, waitFor } from '@testing-library/svelte'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { api } from '../../lib/api'
import type { Report } from '../../lib/types'
import FicheSignalement from './FicheSignalement.svelte'

const r: Report = { id: 's1', created_at: '2026-12-25T10:00:00Z', title: 'Le son coupe', category: 'vocal', platform: 'web', status: 'new', duplicate_of: null, author: 'lea', author_id: 'u1', description: 'Quand je change d’écouteurs.' }

beforeEach(() => {
  localStorage.clear()
  vi.spyOn(api, 'updateReport').mockImplementation(async (_id, m) => ({ ...r, status: m.status as Report['status'], replies: m.reply ? [{ text: m.reply, at: r.created_at }] : undefined }))
  vi.spyOn(api, 'openDM').mockResolvedValue({ id: 'd1' } as never)
  vi.spyOn(api, 'sendDMMessage').mockResolvedValue({} as never)
})
afterEach(() => vi.restoreAllMocks())

const afficher = () => render(FicheSignalement, { signalement: r, autres: [], fail: () => {}, onchange: () => {}, onsupprime: () => {} })

describe('un signalement ouvert', () => {
  it('envoie la réponse en message privé puis la garde sur le signalement', async () => {
    afficher()
    await fireEvent.input(screen.getByLabelText('Répondre à lea'), { target: { value: 'Lesquels ?' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Envoyer la réponse' }))
    await screen.findByText('Ta réponse est partie à lea.')
    expect(api.sendDMMessage).toHaveBeenCalledWith('d1', 'Lesquels ?')
    expect(api.updateReport).toHaveBeenCalledWith('s1', { status: 'new', duplicate_of: undefined, notes: '', reply: 'Lesquels ?' })
    expect(screen.getByRole('link', { name: 'Voir la conversation' })).toHaveAttribute('href', '#/dm/d1')
  })

  it('annonce le message de « Résolu », et n’écrit rien pour les autres états sans le demander', async () => {
    afficher()
    await fireEvent.click(screen.getByRole('button', { name: 'Résolu' }))
    expect((screen.getByLabelText('lea recevra ce message') as HTMLTextAreaElement).value).toContain('est résolu')
    await fireEvent.click(screen.getByRole('button', { name: 'Rejeté' }))
    expect(screen.getByText('Aucun message ne partira.')).toBeInTheDocument()
    await fireEvent.click(screen.getByRole('button', { name: 'Enregistrer' }))
    await waitFor(() => expect(api.updateReport).toHaveBeenCalledWith('s1', { status: 'rejected', duplicate_of: undefined, notes: '', message: '' }))
  })
})
