import { afterEach, describe, expect, it, vi } from 'vitest'
import type { PhotosRecues } from '../../../../web/estompe/src/lib/platform'
import { photosRecues } from './recues'

type Demande = { id: number; op: string; numero: number; position: number }
type Page = { EstompeSession?: unknown; __estompeRecues?: () => void }
const page = window as unknown as Page

function pont(lots: { photos: { nom: string; type: string; contenu: string; tronque?: boolean }[]; ouvrir: boolean; refusees: number }[]) {
  let lot: (typeof lots)[number] | undefined
  const canal = {
    onmessage: null as ((e: { data: string }) => void) | null,
    postMessage(texte: string) {
      const m = JSON.parse(texte) as Demande
      let r: object
      if (m.op === 'recues') {
        lot = lots.shift()
        r = { photos: lot?.photos.map((p) => ({ nom: p.nom, type: p.type, taille: p.contenu.length })) ?? [], ouvrir: !!lot?.ouvrir, refusees: lot?.refusees ?? 0 }
      } else {
        const p = lot!.photos[m.numero]
        r = p.tronque ? { status: 404 } : { donnees: btoa(p.contenu.slice(m.position, m.position + 4)) }
      }
      queueMicrotask(() => canal.onmessage?.({ data: JSON.stringify({ status: 200, ...r, id: m.id }) }))
    },
  }
  page.EstompeSession = canal
}

describe('photos ouvertes ou partagées avec Plbls', () => {
  afterEach(() => { delete page.EstompeSession })

  it('assemble les morceaux de la photo qui a lancé l’app', async () => {
    pont([{ photos: [{ nom: 'IMG_1.jpg', type: 'image/jpeg', contenu: 'abcdefghij' }], ouvrir: true, refusees: 0 }])
    const recevoir = vi.fn<(p: PhotosRecues) => void>()
    const arreter = photosRecues(recevoir)
    await vi.waitFor(() => expect(recevoir).toHaveBeenCalledOnce())
    const lot = recevoir.mock.calls[0][0]
    expect(lot).toMatchObject({ ouvrir: true, refusees: 0 })
    expect(lot.fichiers[0]).toMatchObject({ name: 'IMG_1.jpg', type: 'image/jpeg', size: 10 })
    arreter()
    expect(page.__estompeRecues).toBeUndefined()
  })

  it('ne dit rien sans photo, puis relève un partage reçu app ouverte et compte les photos illisibles', async () => {
    const lots: Parameters<typeof pont>[0] = []
    pont(lots)
    const recevoir = vi.fn<(p: PhotosRecues) => void>()
    const arreter = photosRecues(recevoir)
    lots.push({ photos: [], ouvrir: false, refusees: 0 }, { photos: [{ nom: 'a.png', type: 'image/png', contenu: 'abc' }, { nom: 'b.png', type: 'image/png', contenu: 'abc', tronque: true }], ouvrir: false, refusees: 1 })
    page.__estompeRecues!()
    await vi.waitFor(() => expect(recevoir).toHaveBeenCalledOnce())
    expect(recevoir.mock.calls[0][0]).toMatchObject({ ouvrir: false, refusees: 2 })
    expect(recevoir.mock.calls[0][0].fichiers.map((f) => f.name)).toEqual(['a.png'])
    arreter()
  })
})
