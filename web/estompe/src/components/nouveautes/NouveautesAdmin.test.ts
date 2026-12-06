import { fireEvent, render, screen, waitFor } from '@testing-library/svelte'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { api } from '../../lib/api'
import { confirmation } from '../../lib/confirm.svelte'
import type { ChangelogEntry, ChangelogInput } from '../../lib/types'
import NouveautesAdmin from './NouveautesAdmin.svelte'

const publiee: ChangelogEntry = {
  id: 'n1', version: '0.150.0', title: '', intro: '', warning: '', highlights: [], new: ['Ancienne'], improvements: [], fixes: [],
  published_at: '2026-12-01T10:00:00Z', updated_at: '2026-12-01T10:00:00Z',
}

let notes: ChangelogEntry[]

beforeEach(() => {
  notes = [publiee]
  vi.spyOn(api, 'adminChangelog').mockImplementation(async () => notes)
  vi.spyOn(api, 'createChangelog').mockImplementation(async (c: ChangelogInput) => {
    const n = { ...c, id: 'n2', published_at: c.published ? '2026-12-06T10:00:00Z' : null, updated_at: '2026-12-06T10:00:00Z' }
    notes = [n, ...notes]
    return n
  })
  vi.spyOn(api, 'updateChangelog').mockImplementation(async (id: string, c: ChangelogInput) => {
    const n = { ...c, id, published_at: c.published ? '2026-12-06T11:00:00Z' : null, updated_at: '2026-12-06T11:00:00Z' }
    notes = notes.map((x) => (x.id === id ? n : x))
    return n
  })
})
afterEach(() => { confirmation.en?.resoudre({ ok: false, valeur: '' }); vi.restoreAllMocks() })

describe('administration des notes de version', () => {
  it('liste les notes, rédige un brouillon avec aperçu puis le publie après confirmation', async () => {
    render(NouveautesAdmin, { fail: (e: unknown) => { throw e } })
    await screen.findByText('Estompe 0.150.0')

    await fireEvent.click(screen.getByRole('button', { name: /Nouvelle note/ }))
    const version = screen.getByLabelText('Version') as HTMLInputElement
    await fireEvent.input(version, { target: { value: '0.160.0' } })
    await fireEvent.input(screen.getByLabelText(/^Nouveautés/), { target: { value: 'Une\n\n  Deux ' } })
    await fireEvent.input(screen.getByLabelText(/^Corrections/), { target: { value: 'Trois' } })
    const apercu = screen.getByRole('region', { name: 'Aperçu' })
    expect(apercu.textContent).toContain('Estompe 0.160.0')
    expect([...apercu.querySelectorAll('.nv-tuile li')].map((l) => l.textContent)).toEqual(['NouveauUne', 'NouveauDeux', 'CorrigéTrois'])

    await fireEvent.click(screen.getByRole('button', { name: 'Enregistrer le brouillon' }))
    await screen.findByText('Brouillon enregistré')
    expect(api.createChangelog).toHaveBeenCalledWith({ version: '0.160.0', title: '', intro: '', warning: '', highlights: [], new: ['Une', 'Deux'], improvements: [], fixes: ['Trois'], published: false })

    await fireEvent.click(screen.getByRole('button', { name: /Publier/ }))
    await waitFor(() => expect(confirmation.en?.titre).toBe('Publier la note'))
    confirmation.en?.resoudre({ ok: true, valeur: '' })
    await screen.findByText('Note publiée')
    expect(api.updateChangelog).toHaveBeenCalledWith('n2', expect.objectContaining({ published: true }))
    expect(screen.getByRole('button', { name: 'Repasser en brouillon' })).toBeTruthy()
  })

  it('refuse d’enregistrer une note sans contenu', async () => {
    render(NouveautesAdmin, { fail: (e: unknown) => { throw e } })
    await fireEvent.click(await screen.findByRole('button', { name: /Nouvelle note/ }))
    expect((screen.getByRole('button', { name: 'Enregistrer le brouillon' }) as HTMLButtonElement).disabled).toBe(true)
  })
})
