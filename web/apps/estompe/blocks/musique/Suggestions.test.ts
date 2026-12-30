import { fireEvent, render } from '@testing-library/svelte'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { api } from '../../lib/api'
import type { MusicMeta, WatchState } from '../../lib/types'
import { app } from '../../lib/store.svelte'
import { notify } from '../../../../socle/lib/ui'
import NowPlaying from '../../components/NowPlaying.svelte'
import Suggestions from './Suggestions.svelte'
import { cleMorceau, melanger, rechercheDe } from './suggestions'

const meta = (artist: string, title: string): MusicMeta => ({ artist, title, album: '', duration: 0, cover: '' })
const item = (id: string, m: MusicMeta) => ({ id, provider: 'youtube', video: id, by: 'u', by_id: 'u', meta: m })
const session = (extra: Partial<WatchState> = {}): WatchState => ({ rev: 1, provider: 'youtube', video: 'v', playing: true, pos: 0, rate: 1, at: new Date().toISOString(), host: 'u', host_only: false, by_id: 'u', by: 'u', act: 'play', queue: [], ready: {}, repeat: '', history: [], meta: meta('PNL', 'Au DD'), ...extra })

describe('mélange des suggestions', () => {
  it('alterne les morceaux d’origine, sans doublon ni morceau déjà passé, cinq au plus', () => {
    const l = (artist: string, n: number) => Array.from({ length: n }, (_, i) => ({ artist, title: `T${i}` }))
    const exclus = new Set([cleMorceau({ artist: 'A', title: 't-0' })])
    expect(melanger([l('A', 9), l('B', 2), l('a', 9)], exclus).map((m) => m.artist + m.title)).toEqual(['BT0', 'AT1', 'BT1', 'AT2', 'AT3'])
    expect(melanger([], exclus)).toEqual([])
  })

  it('borne la recherche à 100 caractères', () => {
    expect([...rechercheDe({ artist: 'é'.repeat(60), title: 'x'.repeat(60) })]).toHaveLength(100)
  })
})

describe('suggestions sous la file', () => {
  afterEach(() => vi.restoreAllMocks())

  it('part des trois derniers morceaux et ne cherche sur YouTube qu’au clic', async () => {
    const proches = vi.spyOn(api, 'musicSimilar').mockImplementation(async (a) => {
      if (a === 'Jul') throw new Error('panne')
      return [{ artist: 'Ninho', title: `Comme ${a}` }, { artist: 'Hamza', title: 'Paradise' }]
    })
    const recherche = vi.spyOn(api, 'musicSearch').mockResolvedValue([{ id: 'aaaaaaaaaaa', ...meta('Ninho', 'x') }])
    const onchoisir = vi.fn(async () => true)
    const history = [item('1', meta('Vieux', 'Un')), item('2', meta('Jul', 'Deux')), item('3', meta('Gazo', 'Trois'))]
    const s = session({ history, queue: [item('4', meta('Hamza', 'Paradise'))] })
    const vue = render(Suggestions, { session: s, onchoisir })
    const bouton = await vue.findByRole('button', { name: 'Ajouter « Comme PNL » de Ninho' })
    expect(proches.mock.calls).toEqual([['PNL', 'Au DD'], ['Gazo', 'Trois'], ['Jul', 'Deux']])
    expect(vue.getAllByRole('button')).toHaveLength(2)
    expect(recherche).not.toHaveBeenCalled()
    await vue.rerender({ session: { ...s, rev: 2, playing: false } })
    expect(proches).toHaveBeenCalledTimes(3)
    await fireEvent.click(bouton)
    await vi.waitFor(() => expect(onchoisir).toHaveBeenCalledWith('https://music.youtube.com/watch?v=aaaaaaaaaaa'))
    expect(recherche.mock.calls).toEqual([['Ninho Comme PNL']])
    await vi.waitFor(() => expect(vue.queryByRole('button', { name: /Comme PNL/ })).toBeNull())
  })

  it('le dit quand il n’y a aucune proposition et prévient si le morceau est introuvable', async () => {
    const proches = vi.spyOn(api, 'musicSimilar').mockRejectedValue(new Error('panne'))
    const vue = render(Suggestions, { session: session(), onchoisir: vi.fn() })
    expect(vue.queryByText(/Aucune proposition/)).toBeNull()
    await vue.findByText(/Aucune proposition/)
    expect(vue.queryByRole('heading')).toBeNull()
    vue.unmount()

    proches.mockResolvedValue([{ artist: 'Ninho', title: 'Lettre' }])
    vi.spyOn(api, 'musicSearch').mockResolvedValue([])
    const erreur = vi.spyOn(notify, 'error').mockImplementation(() => undefined as never)
    const onchoisir = vi.fn()
    const autre = render(Suggestions, { session: session(), onchoisir })
    await fireEvent.click(await autre.findByRole('button', { name: /Lettre/ }))
    await vi.waitFor(() => expect(erreur).toHaveBeenCalled())
    expect(onchoisir).not.toHaveBeenCalled()
  })
})

describe('lecture auto', () => {
  afterEach(() => { vi.restoreAllMocks(); vi.unstubAllGlobals(); delete app.music.c1 })

  it('s’active par qui pilote et se montre seulement aux autres', async () => {
    vi.stubGlobal('ResizeObserver', class { observe() {} unobserve() {} disconnect() {} })
    vi.spyOn(api, 'musicSimilar').mockResolvedValue([])
    const auto = vi.spyOn(api, 'musicAuto').mockResolvedValue(undefined as never)
    app.music.c1 = { state: session(), offset: 0 }
    const vue = render(NowPlaying, { channelId: 'c1', people: [] })
    await fireEvent.click(vue.getByRole('checkbox', { name: 'Lecture auto' }))
    expect(auto).toHaveBeenCalledWith('c1', true)
    app.music.c1 = { state: session({ auto: true, host_only: true, host: 'autre' }), offset: 0 }
    await vi.waitFor(() => expect(vue.queryByRole('checkbox', { name: 'Lecture auto' })).toBeNull())
    expect(vue.getByText('Lecture auto')).toBeTruthy()
  })
})
