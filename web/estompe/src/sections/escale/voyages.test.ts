import { createRawSnippet } from 'svelte'
import { render } from '@testing-library/svelte'
import { afterEach, describe, expect, it, vi } from 'vitest'
import ServerRail from '../../components/ServerRail.svelte'
import { ApiError } from '../../lib/api'
import { app } from '../../lib/store.svelte'
import type { voyagesApi } from './api'
import { depotMemoire, ecrireIndex, lireIndex } from './depot'
import { calculEssai, ID_VOYAGE, partageEssai, voyageEssai } from './essais'
import { cranSuivant } from './feuillebas'
import { heureNuit } from './etapes'
import { nommerNuits, rangerLieux, lireLieux } from './geocodage'
import { ordonner } from './ordre'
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

describe('finitions de la surface', () => {
  it('range les voyages : le plus proche d’abord, sans date à la fin, les passés du plus récent au plus ancien', () => {
    const v = (titre: string, depart_at: string | null) => ({ id: titre, titre, depart_at, updated_at: '', calcule_at: null, resume: null })
    const liste = [v('sans date', null), v('loin', '2027-04-01T08:00:00Z'), v('proche', '2027-01-02T08:00:00Z')]
    expect(ordonner(liste, 'avenir').map((x) => x.titre)).toEqual(['proche', 'loin', 'sans date'])
    expect(ordonner(liste.slice(1), 'passes').map((x) => x.titre)).toEqual(['loin', 'proche'])
  })

  it('propose la nuit à mi-parcours quand l’arrivée est avant 19 h', () => {
    expect(heureNuit('2026-06-13T06:00:00Z', '2026-06-13T15:00:00Z')).toBe('12:30')
    expect(heureNuit('2026-06-13T06:00:00Z', '2026-06-13T20:00:00Z')).toBe('19:00')
    expect(heureNuit('2026-06-13T06:00:00Z', '2026-06-14T06:00:00Z')).toBe('19:00')
  })

  it('suit la feuille au doigt : la position la plus proche, ou la suivante après un petit geste', () => {
    const h = [168, 330, 600]
    expect(cranSuivant(h, 1, 340)).toBe(1)
    expect(cranSuivant(h, 1, 420)).toBe(2)
    expect(cranSuivant(h, 1, 260)).toBe(0)
    expect(cranSuivant(h, 1, 120)).toBe(0)
    expect(cranSuivant(h, 2, 700)).toBe(2)
  })

  it('range les communes, puis les lieux connus, puis les adresses', () => {
    const f = (p: object, lon = -1) => ({ geometry: { coordinates: [lon, 47] as [number, number] }, properties: p })
    const adresses = lireLieux({ features: [f({ type: 'street', name: 'Route de Nantes', city: 'Vertou' }), f({ type: 'municipality', city: 'Nantes', name: 'Nantes' }, -1.5)] })
    const connus = lireLieux({ features: [f({ name: ['Aéroport de Nantes-Atlantique'], city: ['Bouguenais'], category: ['aérodrome'], score: 0.85 }, -1.6), f({ name: ['Camping'], category: ['camping'], score: 0.3 }), f({ name: ['La Rochelle'], category: ['lieu-dit habité'], score: 0.9 })] })
    expect(rangerLieux('nantes', adresses, connus).map((l) => l.nom)).toEqual(['Nantes', 'Aéroport de Nantes-Atlantique', 'Route de Nantes'])
    expect(rangerLieux('12 route de Nantes', adresses, connus)[0].nom).toBe('Route de Nantes')
  })

  it('nomme la ville d’une nuit placée par le calcul, et le départ du lendemain', async () => {
    const jours = calculEssai.jours.map((j, i) => ({ ...j, arrivee: i ? j.arrivee : { ...j.arrivee, nom: '' }, depart: i ? { ...j.depart, nom: '' } : j.depart }))
    const c = await nommerNuits({ ...calculEssai, jours }, async () => 'Nevers')
    expect([c.jours[0].arrivee.nom, c.jours[1].depart.nom]).toEqual(['Nevers', 'Nevers'])
    expect(await nommerNuits(calculEssai, async () => 'Nevers')).toBe(calculEssai)
  })
})
