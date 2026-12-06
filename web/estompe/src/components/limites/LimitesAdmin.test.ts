import { fireEvent, render, screen, waitFor } from '@testing-library/svelte'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { api } from '../../lib/api'
import { confirmation } from '../../lib/confirm.svelte'
import type { AdminLimit } from '../../lib/types'
import LimitesAdmin from './LimitesAdmin.svelte'

const MO = 1 << 20
const base = (key: string, label: string, bytes: number, min: number, max: number): AdminLimit =>
  ({ key, label, description: '', bytes, default: bytes, min, max, custom: false, updated_at: null })

let limites: AdminLimit[]

beforeEach(() => {
  limites = [base('storage', 'Stockage total', 20 * 1024 * MO, MO, 64 * 2 ** 40), base('file', 'Fichier joint', 10 * MO, 64 << 10, 1024 * MO)]
  vi.spyOn(api, 'adminLimits').mockImplementation(async () => ({ limits: limites, storage_bytes: 15 * 1024 * MO }))
  vi.spyOn(api, 'setAdminLimit').mockImplementation(async (key: string, bytes: number) => {
    const l = limites.find((x) => x.key === key)!
    return { ...l, bytes, custom: true, updated_at: '2026-12-06T10:00:00Z' }
  })
  vi.spyOn(api, 'resetAdminLimit').mockImplementation(async (key: string) => ({ ...limites.find((x) => x.key === key)! }))
})
afterEach(() => { confirmation.en?.resoudre({ ok: false, valeur: '' }); vi.restoreAllMocks() })

describe('administration des limites de stockage', () => {
  it('modifie une limite dans l’unité choisie, puis lui rend sa valeur par défaut', async () => {
    render(LimitesAdmin, { fail: (e: unknown) => { throw e } })
    const champ = (await screen.findByLabelText('Fichier joint')) as HTMLInputElement
    expect(champ.value).toBe('10')
    expect(screen.getByText(/15 Go/)).toBeTruthy()
    const enregistrer = () => screen.getAllByRole('button', { name: 'Enregistrer' })[1] as HTMLButtonElement
    expect(enregistrer().disabled).toBe(true)

    await fireEvent.input(champ, { target: { value: '2' } })
    await fireEvent.change(screen.getByLabelText('Unité (Fichier joint)'), { target: { value: 'Go' } })
    expect(screen.getByText('Entre 64 Ko et 1 Go')).toBeTruthy()
    expect(enregistrer().disabled).toBe(true)

    await fireEvent.input(champ, { target: { value: '0,5' } })
    await fireEvent.click(enregistrer())
    await screen.findByText('Fichier joint : 512 Mo')
    expect(api.setAdminLimit).toHaveBeenCalledWith('file', 512 * MO)
    expect(champ.value).toBe('512')
    expect(screen.getByText('modifiée')).toBeTruthy()

    await fireEvent.click(screen.getByRole('button', { name: 'Valeur par défaut' }))
    await screen.findByText('Fichier joint : valeur par défaut (10 Mo)')
    expect(champ.value).toBe('10')
  })

  it('demande confirmation avant de réduire le stockage sous la place occupée', async () => {
    render(LimitesAdmin, { fail: (e: unknown) => { throw e } })
    const champ = (await screen.findByLabelText('Stockage total')) as HTMLInputElement
    expect(champ.value).toBe('20')
    await fireEvent.input(champ, { target: { value: '10' } })
    await fireEvent.click(screen.getAllByRole('button', { name: 'Enregistrer' })[0])
    await waitFor(() => expect(confirmation.en?.titre).toBe('Réduire le stockage'))
    confirmation.en?.resoudre({ ok: false, valeur: '' })
    await waitFor(() => expect(confirmation.en).toBeFalsy())
    expect(api.setAdminLimit).not.toHaveBeenCalled()
  })
})
