import { render } from '@testing-library/svelte'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { filmsApi } from '../../lib/api'
import FilmDetail from './FilmDetail.svelte'

const film = { id: 'f', kind: 'movie', title: 'Le Règne', original_title: null, year: 2023, overview: null, genres: [], season: null, episode: null, series_id: null, series_title: null, poster: false, backdrop: false, duration: 7200, available: true, progress: null, audio: [], subtitles: [] }

describe('FilmDetail : sous-titres image', () => {
  afterEach(() => vi.restoreAllMocks())

  it.each([
    [2, '2 pistes de sous-titres image non prises en charge'],
    [1, '1 piste de sous-titres image non prise en charge'],
    [0, null],
    [null, null],
  ])('%s piste(s)', async (nombre, texte) => {
    vi.spyOn(filmsApi, 'item').mockResolvedValue({ ...film, image_subtitles: nombre } as unknown as Awaited<ReturnType<typeof filmsApi.item>>)
    const vue = render(FilmDetail, { id: 'f' })
    await vue.findByRole('heading', { name: 'Le Règne' })
    if (texte) vue.getByText(texte)
    else expect(vue.queryByText(/sous-titres image/)).toBeNull()
  })
})
