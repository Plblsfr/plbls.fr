import { confirmation, ConfirmModal, ContextMenu } from '@plbls/ui-svelte'
import { fireEvent, render, waitFor } from '@testing-library/svelte'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { vigieApi, type Surveillance } from './api'
import VigieAdmin from './VigieAdmin.svelte'
import { router } from '../../lib/route.svelte'

const s: Surveillance = { id: 1, name: 'Site', group: 'Web', kind: 'http', target: 'https://plbls.fr', expected_status: null, expected_text: null, interval_s: 60, timeout_s: 10, public: true, active: true, state: 'up', since: null, latency_ms: 42, error: null, checked_at: null }

afterEach(() => { confirmation.en?.resoudre({ ok: false, valeur: '' }); vi.useRealTimers(); vi.restoreAllMocks(); router.remplacer('#/') })

describe('administration de Vigie', () => {
  it('met en pause, supprime après confirmation et affiche les erreurs', async () => {
    vi.spyOn(vigieApi, 'lister').mockResolvedValue([s])
    const modifier = vi.spyOn(vigieApi, 'modifier').mockRejectedValue(new Error('refusé'))
    const supprimer = vi.spyOn(vigieApi, 'supprimer').mockResolvedValue()
    const vue = render(VigieAdmin)
    const modale = render(ConfirmModal)
    const menu = render(ContextMenu)

    const actions = async (nom: string) => {
      await fireEvent.click(await vue.findByRole('button', { name: 'Actions sur Site' }))
      await fireEvent.click(await menu.findByRole('menuitem', { name: nom }))
    }
    await actions('Mettre en pause')
    expect(await vue.findByText('Action impossible')).toBeInTheDocument()
    expect(modifier).toHaveBeenCalledWith(1, expect.objectContaining({ active: false }))

    await actions('Supprimer')
    await fireEvent.click(await modale.findByRole('button', { name: 'Supprimer' }))
    await waitFor(() => expect(supprimer).toHaveBeenCalledWith(1))
  })

  it('l’erreur de chargement disparaît dès que la liste revient', async () => {
    vi.useFakeTimers()
    vi.spyOn(vigieApi, 'lister').mockRejectedValueOnce(new Error('injoignable')).mockResolvedValue([s])
    const vue = render(VigieAdmin)
    await vi.advanceTimersByTimeAsync(0)
    expect(vue.getByText('Impossible de lire les surveillances pour le moment.')).toBeInTheDocument()
    await vi.advanceTimersByTimeAsync(10_000)
    expect(vue.queryByText('Impossible de lire les surveillances pour le moment.')).toBeNull()
    expect(vue.getByText('Site')).toBeInTheDocument()
  })

  it('cherche par nom ou adresse et dit quand rien ne correspond', async () => {
    router.remplacer('#/admin/vigie?q=plbls')
    vi.spyOn(vigieApi, 'lister').mockResolvedValue([s])
    const vue = render(VigieAdmin)
    expect(await vue.findByText('Site')).toBeInTheDocument()
    router.remplacer('#/admin/vigie?q=zzz')
    expect(await vue.findByText('Aucune surveillance ne correspond.')).toBeInTheDocument()
    expect(vue.queryByText('Site')).toBeNull()
  })
})
