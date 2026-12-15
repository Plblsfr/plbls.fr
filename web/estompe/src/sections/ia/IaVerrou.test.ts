import { fireEvent, render } from '@testing-library/svelte'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const ia = vi.hoisted(() => ({ etat: { configure: true } as { configure: boolean } | null, ouvrir: vi.fn(), effacer: vi.fn() }))
vi.mock('./ia.svelte', () => ({ ia, texteErreur: (e: unknown) => String((e as Error).message) }))

import IaVerrou from './IaVerrou.svelte'

describe('IaVerrou', () => {
  beforeEach(() => {
    ia.etat = { configure: true }
    ia.ouvrir.mockReset().mockResolvedValue(undefined)
  })

  it('mélange pavé et clavier, puis valide avec Entrée', async () => {
    const { getByRole, getByLabelText } = render(IaVerrou)
    await fireEvent.click(getByRole('button', { name: '1' }))
    await fireEvent.click(getByRole('button', { name: '2' }))
    await userEvent.type(getByLabelText('Code PIN, 6 à 12 chiffres'), '3a4567{Enter}')
    expect(ia.ouvrir).toHaveBeenCalledWith('1234567', false)
  })

  it('refuse moins de 6 chiffres et efface au retour arrière du pavé', async () => {
    const { getByRole, getByText } = render(IaVerrou)
    for (const c of ['9', '8', '7']) await fireEvent.click(getByRole('button', { name: c }))
    await fireEvent.click(getByRole('button', { name: 'Effacer le dernier chiffre' }))
    await fireEvent.click(getByRole('button', { name: 'Déverrouiller' }))
    expect(getByText('Encore 4 chiffres.')).toBeTruthy()
    expect(ia.ouvrir).not.toHaveBeenCalled()
  })

  it('création : demande le code deux fois et recommence si différent', async () => {
    ia.etat = { configure: false }
    const { getByLabelText, findByText } = render(IaVerrou)
    await userEvent.type(getByLabelText('Code PIN, 6 à 12 chiffres'), '123456{Enter}')
    await userEvent.type(getByLabelText('Confirmer le code PIN'), '654321{Enter}')
    await findByText(/ne correspondent pas/)
    await userEvent.type(getByLabelText('Code PIN, 6 à 12 chiffres'), '111111{Enter}')
    await userEvent.type(getByLabelText('Confirmer le code PIN'), '111111{Enter}')
    expect(ia.ouvrir).toHaveBeenCalledWith('111111', true)
  })
})
