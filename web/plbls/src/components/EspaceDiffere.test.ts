import { render, screen } from '@testing-library/svelte'
import { expect, it } from 'vitest'
import EspaceDiffere from './EspaceDiffere.svelte'
import { Loader } from '@plbls/ui-svelte'

it('affiche l\'espace une fois chargé, avec ses propriétés', async () => {
  render(EspaceDiffere, { charger: async () => ({ default: Loader }), label: 'Films' })
  expect(await screen.findByRole('status', { name: 'Films' })).toBeTruthy()
})

it('propose de recharger quand le téléchargement échoue', async () => {
  render(EspaceDiffere, { charger: () => Promise.reject(new TypeError('coupé')) })
  expect(await screen.findByRole('button', { name: 'Recharger l’app' })).toBeTruthy()
  expect(screen.getByRole('button', { name: 'Réessayer' })).toBeTruthy()
})
