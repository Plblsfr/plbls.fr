import { fireEvent, render } from '@testing-library/svelte'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import StageTile from './StageTile.svelte'
import type { StageItem } from './stage'

const piste = { attach: () => {}, detach: () => {} }
const ecran: StageItem = { key: 'u1:ecran', userId: 'u1', name: 'Rolls', tile: { sid: 's1', userId: 'u1', name: 'Rolls', screen: true, track: piste as never } }
const avatar: StageItem = { key: 'u2', userId: 'u2', name: 'Bob' }

beforeEach(() => { vi.useFakeTimers() })
afterEach(() => { vi.useRealTimers(); vi.restoreAllMocks() })

describe('tuile de la scène', () => {
  it('met en grand une tuile vidéo d’un simple clic, après le délai du double-clic', async () => {
    const onpin = vi.fn()
    const { container } = render(StageTile, { item: ecran, self: false, onpin })
    await fireEvent.click(container.querySelector('.ptile')!, { detail: 1 })
    expect(onpin).not.toHaveBeenCalled()
    vi.advanceTimersByTime(300)
    expect(onpin).toHaveBeenCalledTimes(1)
  })

  it('ne met pas en grand sur un double-clic, réservé au plein écran', async () => {
    const onpin = vi.fn()
    const { container } = render(StageTile, { item: ecran, self: false, onpin })
    const tuile = container.querySelector('.ptile')!
    await fireEvent.click(tuile, { detail: 1 })
    await fireEvent.click(tuile, { detail: 2 })
    vi.advanceTimersByTime(300)
    expect(onpin).not.toHaveBeenCalled()
  })

  it('ignore les clics sur les boutons de la tuile et les tuiles sans vidéo', async () => {
    const onpin = vi.fn()
    const { container, unmount } = render(StageTile, { item: ecran, self: false, onpin })
    await fireEvent.click(container.querySelector('[aria-label="Plein écran"]')!, { detail: 1 })
    vi.advanceTimersByTime(300)
    expect(onpin).not.toHaveBeenCalled()
    unmount()
    const autre = render(StageTile, { item: avatar, self: false, onpin })
    await fireEvent.click(autre.container.querySelector('.ptile')!, { detail: 1 })
    vi.advanceTimersByTime(300)
    expect(onpin).not.toHaveBeenCalled()
  })
})
