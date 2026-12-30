import { fireEvent, render, screen, waitFor } from '@testing-library/svelte'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { api } from '../../lib/api'
import type { Report } from '$apps/estompe/lib/types'
import FicheSignalement from './FicheSignalement.svelte'

const r: Report = { id: 's1', created_at: '2026-12-25T10:00:00Z', service: 'estompe', title: 'Le son coupe', category: 'vocal', platform: 'web', status: 'new', duplicate_of: null, author: 'lea', description: 'Quand je change d’écouteurs.' }

beforeEach(() => {
  localStorage.clear()
  vi.spyOn(api, 'changerSignalement').mockImplementation(async (_id, m) => ({ ...r, status: m.status as Report['status'], replies: m.reply ? [{ text: m.reply, at: r.created_at }] : undefined }))
})
afterEach(() => vi.restoreAllMocks())

const afficher = () => render(FicheSignalement, { signalement: r, autres: [], fail: () => {}, onchange: () => {}, onsupprime: () => {} })

describe('un signalement ouvert', () => {
  it('envoie la réponse et la garde sur le signalement', async () => {
    afficher()
    await fireEvent.input(screen.getByLabelText('Répondre à lea'), { target: { value: 'Lesquels ?' } })
    await fireEvent.click(screen.getByRole('button', { name: 'Envoyer la réponse' }))
    await screen.findByText('lea verra ta réponse dans « Mes signalements ».')
    expect(api.changerSignalement).toHaveBeenCalledWith('s1', { status: 'new', duplicate_of: undefined, notes: '', reply: 'Lesquels ?' })
  })

  it('annonce le message de « Résolu », et n’écrit rien pour les autres états sans le demander', async () => {
    afficher()
    await fireEvent.click(screen.getByRole('button', { name: 'Résolu' }))
    expect((screen.getByLabelText('lea lira ce message') as HTMLTextAreaElement).value).toContain('est résolu')
    await fireEvent.click(screen.getByRole('button', { name: 'Rejeté' }))
    expect(screen.getByText('lea verra seulement le nouvel état.')).toBeInTheDocument()
    await fireEvent.click(screen.getByRole('button', { name: 'Enregistrer' }))
    await waitFor(() => expect(api.changerSignalement).toHaveBeenCalledWith('s1', { status: 'rejected', duplicate_of: undefined, notes: '', reply: '' }))
  })
})
