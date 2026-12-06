import { fireEvent, render } from '@testing-library/svelte'
import { tick } from 'svelte'
import { expect, it, vi } from 'vitest'
import { voyagesApi } from './api'
import { etapesEssai, ID_VOYAGE, voyageEssai } from './essais'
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

it('ajoute une nuit sans lieu réglée sur l’heure d’arrivée à l’hôtel', async () => {
  const voyage = { ...voyageEssai, etapes: [etapesEssai[0], { ...etapesEssai[3], position: 1 }], calcul: null }
  vi.spyOn(voyagesApi, 'lire').mockResolvedValue(voyage)
  vi.spyOn(voyagesApi, 'vehicules').mockResolvedValue([])
  vi.spyOn(voyagesApi, 'calculer').mockRejectedValue(new Error('sans calcul'))
  const remplacer = vi.spyOn(voyagesApi, 'remplacerEtapes').mockResolvedValue(voyage)
  const vue = render(VoyageEditeur, { id: ID_VOYAGE })
  await fireEvent.click(await vue.findByRole('button', { name: 'Ajouter une nuit' }))
  expect(vue.getByRole('button', { name: 'Nuit' }).getAttribute('aria-pressed')).toBe('true')
  const heure = vue.getByLabelText('Arriver à l’hôtel vers') as HTMLInputElement
  expect(heure.value).toBe('19:00')
  await fireEvent.input(heure, { target: { value: '18:30' } })
  await fireEvent.click(vue.getByRole('button', { name: 'Ajouter l’étape' }))
  expect(remplacer).toHaveBeenCalledTimes(1)
  const etapes = remplacer.mock.calls[0][1]
  expect(etapes.map((e) => e.type)).toEqual(['depart', 'nuit', 'destination'])
  expect(etapes[1]).toMatchObject({ lat: null, lon: null, nuit: { heure_limite: '18:30' } })
})

it('affiche tout le voyage sur plusieurs jours puis revient à un jour', async () => {
  vi.spyOn(voyagesApi, 'lire').mockResolvedValue(voyageEssai)
  vi.spyOn(voyagesApi, 'vehicules').mockResolvedValue([])
  const vue = render(VoyageEditeur, { id: ID_VOYAGE })
  const tout = await vue.findByRole('tab', { name: 'Tout le voyage' })
  await fireEvent.click(tout)
  expect(tout.getAttribute('aria-selected')).toBe('true')
  const jours = vue.getAllByRole('listitem').filter((li) => li.closest('.voy-jours-liste'))
  expect(jours).toHaveLength(voyageEssai.calcul!.jours.length)
  expect(vue.getByText('Tout le voyage', { selector: '.voy-cout-total .voy-lab' })).toBeTruthy()
  await fireEvent.click(jours[1].querySelector('button')!)
  expect(tout.getAttribute('aria-selected')).toBe('false')
  expect(vue.getAllByRole('tab')[2].getAttribute('aria-selected')).toBe('true')
})
