import { describe, expect, it, vi } from 'vitest'
import { ApiError } from '../../socle/http'
import type { Media } from './api'
import { MORCEAU, envoyer, typeDe } from './envoi'

const media = { id: 'm1', name: 'a.jpg' } as Media

describe('typeDe', () => {
  it('garde le type du navigateur ou le déduit de l’extension', () => {
    expect(typeDe('a.jpg', 'image/jpeg')).toBe('image/jpeg')
    expect(typeDe('IMG_1.HEIC', '')).toBe('image/heic')
    expect(typeDe('DSC.NEF')).toBe('image/x-nikon-nef')
    expect(typeDe('v.mov', 'video/quicktime')).toBe('video/quicktime')
    expect(typeDe('logo.svg', 'image/svg+xml')).toBeNull()
    expect(typeDe('notes.txt', 'text/plain')).toBeNull()
  })
})

describe('envoyer', () => {
  it('reprend à la position du serveur, réessaie après une coupure et termine', async () => {
    const f = new File([new Uint8Array(MORCEAU * 2 + 10)], 'v.mp4', { type: 'video/mp4' })
    const positions: number[] = []
    let coupure = true
    const api = {
      annoncer: vi.fn(async (_a: { sha256: string; name: string; size: number; type: string }) => ({ media: null, upload: { id: 'u1', size: f.size, offset: MORCEAU } })),
      morceau: vi.fn(async (_id: string, offset: number, b: Blob) => {
        positions.push(offset)
        if (coupure) { coupure = false; throw new TypeError('Failed to fetch') }
        if (offset === MORCEAU * 2) throw new ApiError(409, 'offset', 'position', { offset: MORCEAU * 2 + 4 })
        return { id: 'u1', size: f.size, offset: offset + b.size }
      }),
      terminer: vi.fn(async () => media),
    }
    const etats: string[] = []
    const r = await envoyer(f, (s) => etats.push(s.etat), api, async () => {})
    expect(r).toEqual({ media, doublon: false })
    expect(positions).toEqual([MORCEAU, MORCEAU, MORCEAU * 2, MORCEAU * 2 + 4])
    expect(api.annoncer.mock.calls[0]?.[0]).toMatchObject({ name: 'v.mp4', size: f.size, type: 'video/mp4' })
    expect(api.annoncer.mock.calls[0]?.[0].sha256).toMatch(/^[0-9a-f]{64}$/)
    expect(etats.at(-1)).toBe('fini')
  })

  it('n’envoie rien pour un fichier déjà présent', async () => {
    const api = { annoncer: vi.fn(async () => ({ media, upload: null })), morceau: vi.fn(), terminer: vi.fn() }
    const r = await envoyer(new File(['x'], 'a.jpg', { type: 'image/jpeg' }), () => {}, api)
    expect(r.doublon).toBe(true)
    expect(api.morceau).not.toHaveBeenCalled()
  })

  it('abandonne après plusieurs coupures ou une erreur du client', async () => {
    const f = new File(['x'], 'a.jpg', { type: 'image/jpeg' })
    const coupe = { annoncer: async () => ({ media: null, upload: { id: 'u', size: 1, offset: 0 } }), morceau: vi.fn(async () => { throw new TypeError('x') }), terminer: vi.fn() }
    await expect(envoyer(f, () => {}, coupe, async () => {})).rejects.toThrow(TypeError)
    expect(coupe.morceau).toHaveBeenCalledTimes(4)
    const refuse = { ...coupe, morceau: vi.fn(async () => { throw new ApiError(400, 'invalid', 'non') }) }
    await expect(envoyer(f, () => {}, refuse, async () => {})).rejects.toThrow('non')
    expect(refuse.morceau).toHaveBeenCalledTimes(1)
    await expect(envoyer(new File(['x'], 'a.txt'), () => {}, coupe)).rejects.toThrow('Format non reconnu')
  })
})
