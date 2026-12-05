import { render, waitFor } from '@testing-library/svelte'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { ApiError } from '../../lib/api'
import { voyagesApi } from './api'
import { ID_MESSAGE, ID_VOYAGE, partageEssai } from './essais'
import VoyageCard from './VoyageCard.svelte'

describe('card de voyage dans un message (C10)', () => {
  afterEach(() => vi.restoreAllMocks())

  it('affiche le voyage partagé et ouvre sa lecture', async () => {
    const partage = vi.spyOn(voyagesApi, 'partage').mockResolvedValue(partageEssai)
    const vue = render(VoyageCard, { id: ID_VOYAGE, message: ID_MESSAGE })
    const lien = await vue.findByRole('link')
    expect(partage).toHaveBeenCalledWith(ID_VOYAGE, ID_MESSAGE)
    expect(lien).toHaveAttribute('href', `#/voyages/partage/${ID_VOYAGE}?m=${ID_MESSAGE}`)
    const texte = vue.container.textContent?.replace(/ /g, ' ') ?? ''
    for (const attendu of ['Lyon → Biarritz', '812 km', '10 h 40', '124,22 €', 'Ouvrir le voyage']) expect(texte).toContain(attendu)
  })

  it('ne montre rien pour un voyage inaccessible', async () => {
    const partage = vi.spyOn(voyagesApi, 'partage').mockRejectedValue(new ApiError(404, 'not_found', 'introuvable'))
    const vue = render(VoyageCard, { id: ID_VOYAGE, message: ID_MESSAGE })
    await waitFor(() => expect(partage).toHaveBeenCalled())
    await Promise.resolve()
    expect(vue.container.querySelector('a')).toBeNull()
  })
})
