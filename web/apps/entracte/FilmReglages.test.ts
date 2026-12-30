import { fireEvent, render } from '@testing-library/svelte'
import { afterEach, describe, expect, it } from 'vitest'
import { setPlatform } from '../../socle/lib/platform'
import { platform as web } from '@platform'
import FilmReglages from './FilmReglages.svelte'

const lu = () => JSON.parse(localStorage.getItem('entracte.lecture') ?? '{}')
const monter = (kind?: 'wifi' | 'cellular' | 'unknown') => {
  setPlatform({ ...web, network: kind ? { kind: () => kind, watch: () => () => {} } : undefined })
  return render(FilmReglages)
}

describe('FilmReglages', () => {
  afterEach(() => { localStorage.clear(); setPlatform(web) })

  it('retient la langue, les sous-titres et l’enchaînement', async () => {
    const vue = monter()
    await fireEvent.change(vue.getByLabelText('Langue audio'), { target: { value: 'vff' } })
    await fireEvent.change(vue.getByLabelText('Sous-titres'), { target: { value: 'forced' } })
    await fireEvent.click(vue.getByLabelText('Enchaîner les épisodes'))
    expect(lu()).toMatchObject({ audio: 'vff', subtitles: 'forced', autoNext: false })
  })

  it('n’affiche l’option Wi-Fi que si l’appareil connaît son réseau, et la retient', async () => {
    for (const kind of [undefined, 'unknown'] as const) {
      const vue = monter(kind)
      expect(vue.queryByLabelText(/Wi-Fi seulement/)).toBeNull()
      vue.unmount()
    }
    const vue = monter('cellular')
    await fireEvent.click(vue.getByLabelText(/Wi-Fi seulement/))
    expect(lu().wifiOnly).toBe(true)
  })
})
