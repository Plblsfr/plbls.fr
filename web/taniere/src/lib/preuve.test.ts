import { describe, expect, it, vi } from 'vitest'
import { ApiError } from './api'
import { avecPreuve, preuve } from './preuve.svelte'

const refus = () => new ApiError(403, 'proof_required', 'Confirme que c’est bien toi pour continuer.')

describe('avecPreuve', () => {
  it('ne demande rien quand la preuve est récente', async () => {
    expect(await avecPreuve(async () => 'fait')).toBe('fait')
    expect(preuve.en).toBeNull()
  })
  it('demande la preuve, puis refait l’action', async () => {
    const action = vi.fn().mockRejectedValueOnce(refus()).mockResolvedValue('fait')
    const suite = avecPreuve(action)
    await vi.waitFor(() => expect(preuve.en).not.toBeNull())
    preuve.en!(true)
    expect(await suite).toBe('fait')
    expect(action).toHaveBeenCalledTimes(2)
  })
  it('ne refait rien si la personne renonce, ni pour un autre refus', async () => {
    const action = vi.fn().mockRejectedValue(refus())
    const suite = avecPreuve(action)
    await vi.waitFor(() => expect(preuve.en).not.toBeNull())
    preuve.en!(false)
    await expect(suite).rejects.toMatchObject({ code: 'proof_required' })
    await expect(avecPreuve(async () => { throw new ApiError(422, 'sql', 'non') })).rejects.toMatchObject({ code: 'sql' })
    expect(action).toHaveBeenCalledTimes(1)
    expect(preuve.en).toBeNull()
  })
})
