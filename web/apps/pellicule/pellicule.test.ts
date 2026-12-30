import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { Album, Media } from './api'

vi.mock('./api', async (orig) => ({ ...(await orig<typeof import('./api')>()), pelliculeApi: { lister: vi.fn(), modifier: vi.fn(), supprimer: vi.fn(), annoncer: vi.fn(), morceau: vi.fn(), terminer: vi.fn(), albums: vi.fn(async () => []), album: vi.fn(), ajouterAuAlbum: vi.fn(async () => ({ added: 1 })) } }))
const { pelliculeApi } = await import('./api')
const { appartient, pellicule } = await import('./pellicule.svelte')

const m = (id: string, taken_at: string, plus: Partial<Media> = {}) => ({ id, taken_at, favorite: false, archived: false, deleted_at: null, ...plus }) as Media

describe('magasin de Pellicule', () => {
  beforeEach(() => { pellicule.reinitialiser(); vi.mocked(pelliculeApi.lister).mockReset() })

  it('range un média dans les bonnes listes', () => {
    expect(appartient(m('a', 'x'), 'all')).toBe(true)
    expect(appartient(m('a', 'x', { archived: true }), 'all')).toBe(false)
    expect(appartient(m('a', 'x', { archived: true, favorite: true }), 'favorites')).toBe(true)
    expect(appartient(m('a', 'x', { deleted_at: 'd', favorite: true }), 'favorites')).toBe(false)
    expect(appartient(m('a', 'x', { deleted_at: 'd' }), 'trash')).toBe(true)
  })

  it('pagine sans doublon et insère un nouveau média à sa date', async () => {
    vi.mocked(pelliculeApi.lister).mockResolvedValueOnce({ media: [m('c', '2026-03-01'), m('a', '2026-01-01')], next: 'k' })
    await pellicule.charger('all')
    pellicule.placer(m('b', '2026-02-01'))
    pellicule.placer(m('z', '2020-01-01'))
    expect(pellicule.listes.all.media.map((x) => x.id)).toEqual(['c', 'b', 'a'])
    vi.mocked(pelliculeApi.lister).mockResolvedValueOnce({ media: [m('a', '2026-01-01'), m('z', '2020-01-01')], next: null })
    await pellicule.charger('all', true)
    expect(pellicule.listes.all.media.map((x) => x.id)).toEqual(['c', 'b', 'a', 'z'])
  })

  it('déplace un média archivé et revient en arrière si le serveur refuse', async () => {
    vi.mocked(pelliculeApi.lister).mockResolvedValueOnce({ media: [m('a', '2026-01-01')], next: null })
    await pellicule.charger('all')
    vi.mocked(pelliculeApi.modifier).mockRejectedValueOnce(new Error('non'))
    await expect(pellicule.modifier(pellicule.listes.all.media[0], { archived: true })).rejects.toThrow()
    expect(pellicule.listes.all.media.map((x) => x.id)).toEqual(['a'])
    vi.mocked(pelliculeApi.modifier).mockResolvedValueOnce(m('a', '2026-01-01', { archived: true }))
    await pellicule.modifier(pellicule.listes.all.media[0], { archived: true })
    expect(pellicule.listes.all.media).toEqual([])
  })

  it('atteint un mois lointain même si une page est déjà en cours de chargement', async () => {
    let fin: (v: unknown) => void = () => {}
    vi.mocked(pelliculeApi.lister)
      .mockReturnValueOnce(new Promise((r) => { fin = r }) as never)
      .mockResolvedValueOnce({ media: [m('b', '2020-05-01T12:00:00')], next: 'k2' })
      .mockResolvedValueOnce({ media: [m('c', '2016-06-01T12:00:00')], next: null })
    const premiere = pellicule.charger('all')
    const saut = pellicule.atteindre('2016-06')
    fin({ media: [m('a', '2026-12-01T12:00:00')], next: 'k1' })
    await Promise.all([premiere, saut])
    expect(pellicule.listes.all.media.map((x) => x.id)).toEqual(['a', 'b', 'c'])
  })

  it('range chaque photo importée dans l’album ouvert et retient la page jusqu’à la fin', async () => {
    const album = { id: 'al', name: 'À imprimer', role: 'owner', count: 0 } as Album
    pellicule.moi = 'moi'
    pellicule.album = { album: { ...album }, media: [], shares: [] }
    let finir: (v: unknown) => void = () => {}
    vi.mocked(pelliculeApi.annoncer)
      .mockResolvedValueOnce({ upload: null, media: m('a', '2026-01-01') })
      .mockReturnValueOnce(new Promise((r) => { finir = r }) as never)
    const partir = () => { const e = new Event('beforeunload', { cancelable: true }); dispatchEvent(e); return e.defaultPrevented }
    pellicule.importer(['a.jpg', 'b.jpg'].map((n) => new File([n], n, { type: 'image/jpeg' })), album)
    expect(partir()).toBe(true)
    await vi.waitFor(() => expect(pellicule.album?.media.map((x) => x.id)).toEqual(['a']))
    await vi.waitFor(() => expect(localStorage.getItem('estompe.pellicule.import.moi')).toBe('1'))
    await vi.waitFor(() => expect(pelliculeApi.annoncer).toHaveBeenCalledTimes(2))
    finir({ upload: null, media: m('b', '2026-02-01') })
    await vi.waitFor(() => expect(partir()).toBe(false))
    expect(pellicule.album?.media.map((x) => x.id)).toEqual(['b', 'a'])
    expect(pellicule.album?.album.count).toBe(2)
    expect(vi.mocked(pelliculeApi.ajouterAuAlbum).mock.calls).toEqual([['al', ['a']], ['al', ['b']]])
    expect(localStorage.getItem('estompe.pellicule.import.moi')).toBeNull()
  })

  it('garde les fichiers qui ne sont pas partis et ne renvoie qu’eux', async () => {
    vi.mocked(pelliculeApi.annoncer).mockReset().mockRejectedValueOnce(new TypeError('Failed to fetch')).mockResolvedValue({ upload: null, media: m('a', '2026-01-01') })
    pellicule.importer(['a.jpg', 'b.jpg'].map((n) => new File([n], n, { type: 'image/jpeg' })))
    await vi.waitFor(() => expect(pellicule.imports.map((i) => [i.nom, i.suivi.etat])).toEqual([['a.jpg', 'erreur']]))
    expect(pellicule.imports[0].suivi.erreur).toBe('Le serveur de Pellicule ne répond pas. Réessaie dans un instant.')
    pellicule.reessayer()
    await vi.waitFor(() => expect(pelliculeApi.annoncer).toHaveBeenCalledTimes(3))
    await vi.waitFor(() => expect(pellicule.imports).toEqual([]))
  })

  it('annonce un import coupé, puis l’oublie', async () => {
    pellicule.moi = 'moi'
    localStorage.setItem('estompe.pellicule.import.moi', '9')
    await pellicule.verifierImportInterrompu()
    expect(pellicule.importInterrompu).toBe(9)
    pellicule.oublierImportInterrompu()
    await pellicule.verifierImportInterrompu()
    expect(pellicule.importInterrompu).toBe(0)
  })
})
