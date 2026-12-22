import { afterEach, describe, it, expect, vi } from 'vitest'
import { router } from '../../../../web/estompe/src/lib/route.svelte'
import { notifications, onToastAction } from './notifications'

const fenetre = vi.hoisted(() => ({ setOverlayIcon: vi.fn(async (_?: unknown) => {}) }))
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => fenetre }))
vi.mock('@tauri-apps/api/image', () => ({
  Image: {
    new: async (rgba: Uint8Array, width: number, height: number) => ({ octets: rgba.length, width, height }),
    fromBytes: async () => { throw new Error('feature image-png absente') },
  },
}))

describe('pastille de la barre des tâches', () => {
  afterEach(() => vi.restoreAllMocks())
  it('pose l’image en pixels bruts puis la retire, dans l’ordre des appels', async () => {
    const g = { beginPath() {}, arc() {}, fill() {}, fillText: vi.fn(), getImageData: () => ({ data: new Uint8ClampedArray(32 * 32 * 4) }) }
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(g as never)
    await Promise.all([notifications.setBadge!(12), notifications.setBadge!(0)])
    expect(g.fillText).toHaveBeenCalledWith('9+', 16, 17)
    expect(fenetre.setOverlayIcon.mock.calls).toEqual([[{ octets: 4096, width: 32, height: 32 }], []])
  })
})

describe('onToastAction', () => {
  it('« read » marque la conversation lue sans naviguer', () => {
    const read: string[] = []
    const before = router.current
    onToastAction({ action: 'read', href: '/#/dm/d1', conv: 'd:d1' }, (c) => read.push(c))
    expect(read).toEqual(['d:d1'])
    expect(router.current).toBe(before)
  })
  it('clic ou « Répondre » ouvre la conversation', () => {
    const read: string[] = []
    onToastAction({ action: 'open', href: '/#/dm/d1', conv: 'd:d1' }, (c) => read.push(c))
    expect(read).toEqual([])
    expect(location.hash).toContain('d1')
  })
})
