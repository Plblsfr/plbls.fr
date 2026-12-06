import { render } from '@testing-library/svelte'
import { tick } from 'svelte'
import { expect, it, vi } from 'vitest'
import { voyagesApi } from './api'
import { ID_VOYAGE, voyageEssai } from './essais'
import VoyageEditeur from './VoyageEditeur.svelte'

vi.mock('./Carte.svelte', async () => ({ default: (await import('./essais-carte.svelte')).default }))

it('ouvre le voyage une seule fois sans boucler sur ses propres écritures', async () => {
  const lire = vi.spyOn(voyagesApi, 'lire').mockResolvedValue(voyageEssai)
  const vehicules = vi.spyOn(voyagesApi, 'vehicules').mockResolvedValue([])
  render(VoyageEditeur, { id: ID_VOYAGE })
  for (let i = 0; i < 10; i++) { await new Promise((r) => setTimeout(r, 0)); await tick() }
  expect(lire).toHaveBeenCalledTimes(1)
  expect(vehicules).toHaveBeenCalledTimes(1)
})
