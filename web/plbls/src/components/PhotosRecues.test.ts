import { fireEvent, render } from '@testing-library/svelte'
import { tick } from 'svelte'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { platform, setPlatform, type PhotosRecues as Lot } from '../../../socle/lib/platform'
import '../services'
import { app } from '../../../apps/estompe/lib/store.svelte'
import type { DM } from '../../../apps/estompe/lib/types'
import { pellicule } from '../../../apps/pellicule/pellicule.svelte'
import PhotosRecues from './PhotosRecues.svelte'

const photo = (nom: string) => new File(['x'], nom, { type: 'image/jpeg' })
const dm = (id: string, pseudo: string) => ({ id, other: { id: `u-${id}`, pseudo } }) as unknown as DM
const origine = { ...platform }
let donner: (lot: Lot) => void

beforeEach(() => {
  let n = 0
  URL.createObjectURL = vi.fn(() => `blob:${++n}`)
  URL.revokeObjectURL = vi.fn()
  setPlatform({ ...origine, photosRecues: (recevoir) => { donner = recevoir; return () => {} } })
  app.dms = [dm('d1', 'Léa'), dm('d2', 'Tom')]
  app.inscrits.pellicule = true
})
afterEach(() => { setPlatform(origine); app.dms = []; app.inscrits.pellicule = false; app.fichiersAJoindre = null; location.hash = '' })

it('un partage se joint au brouillon de la conversation choisie, sans rien envoyer', async () => {
  const v = render(PhotosRecues)
  donner({ ouvrir: false, fichiers: [photo('a.jpg'), photo('b.jpg')], refusees: 0 })
  await tick()
  await fireEvent.input(v.getByRole('searchbox'), { target: { value: 'lea' } })
  expect(v.queryByRole('option', { name: /Tom/ })).toBeNull()
  await fireEvent.click(v.getByRole('option', { name: /Léa/ }))
  await vi.waitFor(() => expect(app.fichiersAJoindre).not.toBeNull())
  expect(app.fichiersAJoindre?.key).toBe('d:d1')
  expect(app.fichiersAJoindre?.fichiers.map((f) => f.name)).toEqual(['a.jpg', 'b.jpg'])
  expect(location.hash).toBe('#/dm/d1')
  expect(v.queryByRole('searchbox')).toBeNull()
})

it('« Ouvrir avec » affiche la photo, puis propose de l’ajouter à Pellicule', async () => {
  const importer = vi.spyOn(pellicule, 'importer').mockReturnValue(0)
  const v = render(PhotosRecues)
  const f = photo('IMG_1.jpg')
  donner({ ouvrir: true, fichiers: [f], refusees: 0 })
  await tick()
  expect(v.getByRole('dialog', { name: 'IMG_1.jpg' })).toBeInTheDocument()
  await fireEvent.click(v.getByRole('button', { name: 'Envoyer ou garder' }))
  await fireEvent.click(v.getByRole('button', { name: 'Ajouter à Pellicule' }))
  expect(importer).toHaveBeenCalledWith([f])
})
