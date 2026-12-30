import { fireEvent, render } from '@testing-library/svelte'
import { beforeEach, expect, it, vi } from 'vitest'

const { api, confirmer } = vi.hoisted(() => ({ api: { myReports: vi.fn(), sendReport: vi.fn() }, confirmer: vi.fn() }))
vi.mock('../../../apps/estompe/lib/api', async (original) => ({ ...(await original<object>()), api }))
vi.mock('@plbls/ui-svelte', async (original) => ({ ...(await original<object>()), confirmer }))

import SuppressionCompte from './SuppressionCompte.svelte'

const demande = (status: string) => ({ id: '1', category: 'compte', status, created_at: '2026-12-30T10:00:00Z' })
beforeEach(() => void vi.resetAllMocks())

it('envoie la demande après confirmation, une seule fois', async () => {
  api.myReports.mockResolvedValueOnce([]).mockResolvedValue([demande('new')])
  api.sendReport.mockResolvedValue({ id: '1', status: 'new' })
  confirmer.mockResolvedValueOnce(false).mockResolvedValue(true)
  const v = render(SuppressionCompte)
  const bouton = await v.findByRole('button', { name: 'Supprimer mon compte' })
  await fireEvent.click(bouton)
  expect(api.sendReport).not.toHaveBeenCalled()
  await fireEvent.click(bouton)
  await v.findByText(/Demande envoyée le 30 décembre 2026/)
  expect(api.sendReport).toHaveBeenCalledWith(expect.objectContaining({ category: 'compte', service: 'estompe' }))
  expect(v.queryByRole('button', { name: 'Supprimer mon compte' })).toBeNull()
})

it('laisse redemander quand la demande précédente est classée', async () => {
  api.myReports.mockResolvedValue([demande('rejected')])
  expect(await render(SuppressionCompte).findByRole('button', { name: 'Supprimer mon compte' })).toBeTruthy()
})
