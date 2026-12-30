import { fireEvent, render } from '@testing-library/svelte'
import { beforeEach, expect, it, vi } from 'vitest'
import { router } from '../../socle/lib/route.svelte'
import { voyagesApi } from './api'
import { voyageEssai } from './essais'
import VoyageEnvoi from './VoyageEnvoi.svelte'
import { voyages } from './voyages.svelte'

beforeEach(() => { voyages.ouvert = null })

it('calcule l’itinéraire dans la fenêtre, puis laisse partager', async () => {
  const sans = { ...voyageEssai, calcul: null }
  vi.spyOn(voyagesApi, 'lire').mockResolvedValue(sans)
  const calculer = vi.spyOn(voyagesApi, 'calculer').mockResolvedValue(voyageEssai.calcul!)
  const vue = render(VoyageEnvoi, { voyage: sans, onclose: vi.fn() })
  await fireEvent.click(vue.getByRole('button', { name: 'Calculer l’itinéraire' }))
  expect(await vue.findByRole('button', { name: 'Envoyer' })).toBeInTheDocument()
  expect(calculer).toHaveBeenCalledExactlyOnceWith(voyageEssai.id)
  expect(vue.getByRole('article', { name: `Voyage ${voyageEssai.titre}` })).toBeInTheDocument()
})

it('dit ce qui manque à un voyage incomplet et l’ouvre', async () => {
  const go = vi.spyOn(router, 'go').mockImplementation(() => {})
  const onclose = vi.fn()
  const vue = render(VoyageEnvoi, { voyage: { ...voyageEssai, etapes: [], calcul: null }, onclose })
  expect(vue.getByText('Ajoute un départ.')).toBeInTheDocument()
  await fireEvent.click(vue.getByRole('button', { name: 'Compléter le voyage' }))
  expect(onclose).toHaveBeenCalledOnce()
  expect(go).toHaveBeenCalledWith(`#/voyages/v/${voyageEssai.id}`)
})
