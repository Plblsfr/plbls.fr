import { afterEach, describe, expect, it, vi } from 'vitest'
import { pipAuto } from './video'

describe('pipAuto', () => {
  afterEach(() => vi.unstubAllGlobals())

  it('passe en fenêtre flottante la dernière vidéo inscrite, puis la précédente quand elle part', () => {
    const handlers: ((() => void) | null)[] = []
    vi.stubGlobal('navigator', { mediaSession: { setActionHandler: (_: string, h: (() => void) | null) => handlers.push(h) } })
    vi.stubGlobal('document', { pictureInPictureEnabled: true })
    const video = () => ({ requestPictureInPicture: vi.fn(() => Promise.resolve()) }) as unknown as HTMLVideoElement & { requestPictureInPicture: ReturnType<typeof vi.fn> }
    const a = video()
    const b = video()
    const finA = pipAuto(a)
    const finB = pipAuto(b)
    handlers.at(-1)?.()
    expect(b.requestPictureInPicture).toHaveBeenCalled()
    finB()
    handlers.at(-1)?.()
    expect(a.requestPictureInPicture).toHaveBeenCalled()
    finA()
    expect(handlers.at(-1)).toBeNull()
  })

  it('ne fait rien sans fenêtre flottante disponible', () => {
    const setActionHandler = vi.fn()
    vi.stubGlobal('navigator', { mediaSession: { setActionHandler } })
    vi.stubGlobal('document', { pictureInPictureEnabled: false })
    pipAuto({} as HTMLVideoElement)()
    expect(setActionHandler).not.toHaveBeenCalled()
  })
})
