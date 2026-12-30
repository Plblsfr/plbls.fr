import { beforeEach, describe, expect, it, vi } from 'vitest'
import { api, ApiError } from '../../lib/api'
import { notify } from '../../../../socle/lib/ui'
import type { DrawState } from './draw'
import { draw, quitterPartie } from './draw.svelte'

const partie = () => ({ state: { rev: 1, phase: 'lobby' } as DrawState, offset: 0, me: {}, chat: [], strokes: [], seq: 0, v: 0, epoch: 0, hidden: false })

describe('quitter une partie de dessin', () => {
  beforeEach(() => {
    vi.restoreAllMocks()
    draw.games = { v1: partie() }
  })

  it('sort tout de suite, prévient le serveur et propose de revenir', async () => {
    const quitter = vi.spyOn(api, 'drawLeave').mockResolvedValue()
    const revenir = vi.spyOn(api, 'drawJoin').mockResolvedValue()
    const dit = vi.spyOn(notify, 'ok').mockImplementation(() => undefined as never)
    await quitterPartie('v1')
    await quitterPartie('v1')
    expect(quitter).toHaveBeenCalledOnce()
    expect(draw.games.v1.hidden).toBe(true)
    await dit.mock.calls[0][1]?.run()
    expect(revenir).toHaveBeenCalledWith('v1')
    expect(draw.games.v1.hidden).toBe(false)
  })

  it('sort aussi quand le serveur ne connaît pas encore cette action', async () => {
    vi.spyOn(api, 'drawLeave').mockRejectedValue(new ApiError(404, 'not_found', ''))
    vi.spyOn(notify, 'ok').mockImplementation(() => undefined as never)
    await quitterPartie('v1')
    expect(draw.games.v1.hidden).toBe(true)
  })

  it('reste dans la partie et le dit quand la sortie échoue', async () => {
    vi.spyOn(api, 'drawLeave').mockRejectedValue(new ApiError(500, 'internal', ''))
    const rate = vi.spyOn(notify, 'error').mockImplementation(() => undefined as never)
    await quitterPartie('v1')
    expect(draw.games.v1.hidden).toBe(false)
    expect(rate).toHaveBeenCalledOnce()
  })
})
