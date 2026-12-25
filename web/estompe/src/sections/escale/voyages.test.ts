import { createRawSnippet } from 'svelte'
import { render } from '@testing-library/svelte'
import { afterEach, describe, expect, it, vi } from 'vitest'
import ServerRail from '../../components/ServerRail.svelte'
import { ApiError } from '../../lib/api'
import { app } from '../../lib/store.svelte'
import type { voyagesApi } from './api'
import { depotMemoire, ecrireIndex, lireIndex } from './depot'
import { calculEssai, ID_VOYAGE, partageEssai, voyageEssai } from './essais'
import { EtatVoyages, horsReseau, messageCalcul, voyagesActifs } from './voyages.svelte'

type Api = typeof voyagesApi
const fausseApi = (p: Partial<Record<keyof Api, unknown>>) => p as unknown as Api
const avecDepots = () => {
  const depots = new Map<string, ReturnType<typeof depotMemoire>>()
  const fabrique = (compte: string) => { if (!depots.has(compte)) depots.set(compte, depotMemoire()); return depots.get(compte)! }
  return { depots, fabrique }
}
describe('section Voyages (Escale)', () => {
  afterEach(() => { app.escale = false })

  it('n’apparaît qu’avec la permission escale:access annoncée par Escale', () => {
    expect(voyagesActifs()).toBe(false)
    app.escale = true
    expect(voyagesActifs()).toBe(true)
  })

  it('retire l’entrée Voyages du rail sans accès à Escale', () => {
    Element.prototype.scrollIntoView ??= () => {}
    app.escale = true
    const avec = render(ServerRail, { onadd: () => {}, onserver: () => {}, replie: false, onbascule: () => {}, deplie: createRawSnippet(() => ({ render: () => '<span></span>' })) })
    expect(avec.container.querySelector('a[href="#/voyages"]')).not.toBeNull()
    avec.unmount()
    app.escale = false
    const sans = render(ServerRail, { onadd: () => {}, onserver: () => {}, replie: false, onbascule: () => {}, deplie: createRawSnippet(() => ({ render: () => '<span></span>' })) })
    expect(sans.container.querySelector('a[href^="#/voyages"]')).toBeNull()
  })
})

describe('état des voyages hors ligne (C11)', () => {
  afterEach(() => localStorage.clear())

  it('renomme un voyage depuis la liste sans l’ouvrir', async () => {
    const { fabrique } = avecDepots()
    const etat = new EtatVoyages(fausseApi({ modifier: vi.fn(async (_id: string, p: { titre?: string }) => ({ ...voyageEssai, ...p })) }), fabrique)
    etat.liste = [{ id: ID_VOYAGE, titre: 'Avant', depart_at: null, updated_at: '', calcule_at: null, resume: null }]
    await etat.renommer(ID_VOYAGE, 'Après')
    expect(etat.liste[0].titre).toBe('Après')
    expect(etat.ouvert).toBeNull()
  })

  it('enregistre le voyage calculé puis le relit sans réseau', async () => {
    const { depots, fabrique } = avecDepots()
    const lire = vi.fn(async () => ({ ...voyageEssai, calcul: null }))
    const etat = new EtatVoyages(fausseApi({ lire, calculer: vi.fn(async () => calculEssai) }), fabrique)
    await etat.demarrer('moi')
    await etat.ouvrir(ID_VOYAGE)
    expect(await depots.get('moi')?.lire(ID_VOYAGE)).toBeNull()
    await etat.calculer()
    expect((await depots.get('moi')?.lire(ID_VOYAGE))?.calcul?.totaux.total_cents).toBe(12422)
    expect(lireIndex()).toMatchObject({ compte: 'moi', voyages: [{ id: ID_VOYAGE, titre: 'Lyon → Biarritz' }] })
    lire.mockRejectedValueOnce(new TypeError('Failed to fetch'))
    await etat.ouvrir(ID_VOYAGE)
    expect(etat.horsLigne).toBe(true)
    expect(etat.ouvert?.calcul?.jours).toHaveLength(2)
    expect(etat.gardeAt).not.toBe('')
  })

  it('ne masque pas les vraies erreurs derrière la copie locale', async () => {
    const { fabrique } = avecDepots()
    const etat = new EtatVoyages(fausseApi({ lire: vi.fn(async () => { throw new ApiError(404, 'not_found', 'introuvable') }) }), fabrique)
    await etat.demarrer('moi')
    await expect(etat.ouvrir(ID_VOYAGE)).rejects.toBeInstanceOf(ApiError)
  })

  it('garde un voyage partagé et le rend sans réseau', async () => {
    const { fabrique } = avecDepots()
    const partage = vi.fn(async () => partageEssai)
    const etat = new EtatVoyages(fausseApi({ partage }), fabrique)
    await etat.demarrer('moi')
    await etat.partage(ID_VOYAGE, '81273645')
    await vi.waitFor(() => expect(lireIndex()?.voyages[0]).toMatchObject({ id: ID_VOYAGE, partage: true }))
    partage.mockRejectedValueOnce(new TypeError('Failed to fetch'))
    expect((await etat.partage(ID_VOYAGE, '81273645')).lecture_seule).toBe(true)
  })

  it('efface les feuilles d’un autre compte au démarrage', async () => {
    const { depots, fabrique } = avecDepots()
    await fabrique('ancien').enregistrer({ ...voyageEssai, garde_at: '2026-06-12T17:00:00Z' })
    ecrireIndex({ compte: 'ancien', voyages: [{ id: ID_VOYAGE, titre: 'Lyon → Biarritz', garde_at: '2026-06-12T17:00:00Z' }] })
    const etat = new EtatVoyages(fausseApi({}), fabrique)
    await etat.demarrer('moi')
    expect(await depots.get('ancien')?.tous()).toEqual([])
    expect(lireIndex()).toBeNull()
    expect(etat.gardes).toEqual([])
  })

  it('reconnaît une coupure réseau et explique les erreurs de calcul', () => {
    expect(horsReseau(new TypeError('Failed to fetch'))).toBe(true)
    expect(horsReseau(new ApiError(0, '', ''))).toBe(true)
    expect(horsReseau(new ApiError(500, '', ''))).toBe(false)
    expect(messageCalcul(new ApiError(422, 'no_route', ''))).toBe('Aucun itinéraire trouvé entre ces étapes.')
    expect(messageCalcul(new ApiError(0, 'timeout', 'Le serveur ne répond pas.'))).toMatch(/trop de temps/)
    expect(messageCalcul(new ApiError(504, 'http_504', 'Gateway Timeout'))).toMatch(/trop de temps/)
    expect(messageCalcul(new TypeError('x'))).toMatch(/n’a pas pu être joint/)
    const enLigne = vi.spyOn(navigator, 'onLine', 'get').mockReturnValue(false)
    expect(messageCalcul(new TypeError('x'))).toBe('Pas de réseau : réessaie une fois reconnecté.')
    enLigne.mockRestore()
  })
})
