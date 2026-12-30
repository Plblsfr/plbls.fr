import '../../plbls/src/services'
import { render } from '@testing-library/svelte'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { router } from '../../socle/lib/route.svelte'
import OfflineView from '../../plbls/src/views/OfflineView.svelte'
import { ecrireIndex, type Depot, type VoyageGarde } from './depot'
import { ID_VOYAGE, voyageEssai } from './essais'

const garde: VoyageGarde = { ...voyageEssai, garde_at: '2026-12-20T10:00:00Z' }
vi.mock('./depot', async (orig) => ({
  ...(await orig<typeof import('./depot')>()),
  depotPour: () => ({ lire: async (id: string) => (id === garde.id ? garde : null), tous: async () => [garde] }) as unknown as Depot,
}))

const index = () => ecrireIndex({ compte: 'moi', voyages: [{ id: garde.id, titre: garde.titre, garde_at: garde.garde_at }] })

describe('écran hors ligne', () => {
  afterEach(() => { localStorage.clear(); router.remplacer('#/') })

  it('liste les feuilles de route gardées', async () => {
    index()
    const vue = render(OfflineView)
    expect(vue.getByText('Ce que tu as enregistré ici reste consultable.', { exact: false })).toBeInTheDocument()
    expect(vue.getByRole('link', { name: /Ouvrir la feuille de route/ })).toHaveAttribute('href', `#/voyages/v/${ID_VOYAGE}/feuille`)
    expect(await vue.findByText(/de route$/)).toBeInTheDocument()
  })

  it('ouvre une feuille gardée depuis son adresse, et le dit quand elle manque', async () => {
    index()
    router.remplacer(`#/voyages/v/${ID_VOYAGE}/feuille`)
    const vue = render(OfflineView)
    await vi.waitFor(() => expect(vue.container.querySelector('.hors-ligne-feuille')).not.toBeNull())
    expect(vue.queryByRole('heading', { name: 'Hors ligne' })).toBeNull()
    router.remplacer('#/voyages/v/autre')
    expect(await vue.findByText('Ce voyage n’est pas enregistré sur cet appareil.')).toBeInTheDocument()
  })
})
