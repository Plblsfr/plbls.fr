import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { ApiError, filmsApi } from '../../lib/api'
import type { FilmItem } from './films'
import type { EtatFichier, Stockage } from './stockage'
import { Enregistrements, HorsLigne } from './telechargements.svelte'
import {
  apresRenouvellement, choixQualites, cleFichier, depuisPreparation, estimation, etatLisible, INDEX, joursRestants, lienFichier, lireIndex, lisible, qualiteRetenue, taille,
  trierTelechargements, type Preparation, type Telechargement,
} from './telechargements'

const JOUR = 86_400_000
const NOW = Date.parse('2026-12-01T12:00:00Z')

const film = (id: string, o: Partial<FilmItem> = {}): FilmItem => ({
  id, kind: 'movie', title: `Titre ${id}`, year: 2020, overview: null, duration: 3600, genres: [], season: null, episode: null, series_id: null, series_title: null,
  poster: false, backdrop: false, progress: null, ...o,
})

const prep = (o: Partial<Preparation> = {}): Preparation => ({
  id: 'p1', title_id: 'a', quality: '720p', audio: 0, state: 'queued', progress: 0, size: null, estimated_size: 1000, duration: 3600, error: null, ...o,
})

const telechargement = (o: Partial<Telechargement> = {}): Telechargement => ({
  id: 'a', item: film('a'), quality: '720p', audio: 0, preparation: 'p1', etat: 'pret', avancement: 1, recu: 500, taille: 500, estimee: 1000, url: null,
  sousTitres: [], affiche: false, expire: new Date(NOW + 10 * JOUR).toISOString(), ajoute: new Date(NOW).toISOString(), erreur: null, position: 0, aEnvoyer: false, ...o,
})

describe('téléchargements : calculs', () => {
  it('estime la taille selon le débit du palier, comme le serveur', () => {
    expect(estimation(3600, '720p')).toBe(1_872_000_000)
    expect(estimation(100, '480p')).toBe(20_750_000)
    expect(choixQualites(['original', '720p'], 60).map((c) => c.label)).toEqual(['Originale', '720p'])
    expect(choixQualites(undefined, 60).map((c) => c.q)).toEqual(['original'])
    expect(taille(1_872_000_000)).toBe('1,7 Go')
    expect(taille(20_750_000)).toBe('20 Mo')
    expect(taille(null)).toBe('')
  })

  it('reprend la qualité retenue si le titre la propose, sinon 720p ou la plus basse', () => {
    const avec = (v: string | null) => ({ getItem: () => v })
    expect(qualiteRetenue(avec('480p'), ['original', '720p', '480p'])).toBe('480p')
    expect(qualiteRetenue(avec('1080p'), ['original', '720p', '480p'])).toBe('720p')
    expect(qualiteRetenue(avec(null), ['original', '480p'])).toBe('480p')
    expect(qualiteRetenue(null, undefined)).toBe('original')
  })

  it('suit la préparation du serveur jusqu’au lien du fichier', () => {
    const t = telechargement({ etat: 'preparation', taille: null, recu: 0, expire: null })
    expect(depuisPreparation(t, prep({ state: 'running', progress: 0.4 }))).toMatchObject({ etat: 'preparation', avancement: 0.4 })
    expect(depuisPreparation(t, prep({ state: 'failed', error: 'plus de place' }))).toMatchObject({ etat: 'erreur', erreur: 'plus de place' })
    const pret = depuisPreparation(t, prep({ state: 'ready', size: 900, url: '/download/j', expires_at: 'E', subtitles: [{ n: 1, label: 'Français', language: 'fr', url: '/download/j/sub/1' }] }))
    expect(pret).toMatchObject({ etat: 'telechargement', taille: 900, url: '/download/j', expire: 'E', sousTitres: [{ n: 1, label: 'Français', language: 'fr' }] })
    expect(depuisPreparation(telechargement(), prep({ state: 'ready', size: 500, url: '/u' })).etat).toBe('pret')
  })

  it('renouvelle les titres disponibles et retire les autres', () => {
    const liste = [telechargement({ id: 'a' }), telechargement({ id: 'b' }), telechargement({ id: 'c', etat: 'preparation' })]
    const r = apresRenouvellement(liste, { expires_at: 'NOUVELLE', items: [{ id: 'a', available: true }, { id: 'b', available: false }] })
    expect(r.retirer.map((t) => t.id)).toEqual(['b'])
    expect(r.garder.map((t) => [t.id, t.expire])).toEqual([['a', 'NOUVELLE'], ['c', liste[2].expire]])
  })

  it('refuse un téléchargement expiré et décrit chaque état', () => {
    expect(lisible(telechargement(), NOW)).toBe(true)
    expect(lisible(telechargement(), NOW + 11 * JOUR)).toBe(false)
    expect(lisible(telechargement({ etat: 'telechargement' }), NOW)).toBe(false)
    expect(joursRestants(telechargement(), NOW)).toBe(10)
    expect(etatLisible(telechargement(), NOW)).toBe('1 Mo · 10 jours restants')
    expect(etatLisible(telechargement(), NOW + 11 * JOUR)).toMatch(/^Expiré/)
    expect(etatLisible(telechargement({ etat: 'preparation', avancement: 0 }), NOW)).toBe('En attente du serveur')
    expect(etatLisible(telechargement({ etat: 'telechargement', recu: 250, taille: 500 }), NOW)).toBe('Téléchargement · 50 % de 1 Mo')
  })

  it('trie par série, saison et épisode, et relit un index abîmé sans planter', () => {
    const e = (id: string, saison: number, episode: number) => telechargement({ id, item: film(id, { kind: 'episode', series_title: 'Série', season: saison, episode }) })
    expect(trierTelechargements([e('x', 2, 1), telechargement({ id: 'f', item: film('f', { title: 'Abc' }) }), e('y', 1, 3), e('z', 1, 2)]).map((t) => t.id)).toEqual(['f', 'z', 'y', 'x'])
    const store = (v: string) => ({ getItem: (k: string) => (k === INDEX ? v : null) })
    expect(lireIndex(store('pas du json'))).toEqual([])
    expect(lireIndex(store(JSON.stringify([{ id: 1 }, telechargement({ id: 'ok' }), { ...telechargement(), quality: '4k' }]))).map((t) => t.id)).toEqual(['ok'])
  })
})

function fauxStockage() {
  const etats = new Map<string, EtatFichier>()
  const s = {
    etats,
    demarrer: vi.fn((cle: string, _url: string, t: number) => { etats.set(cle, { recu: t, taille: t, enCours: false, erreur: null }) }),
    arreter: vi.fn(),
    etat: vi.fn(async (cle: string) => etats.get(cle) ?? null),
    retirer: vi.fn(async (cle: string) => { etats.delete(cle) }),
    source: vi.fn(async (cle: string) => `blob:${cle}`),
    ecrire: vi.fn(async () => {}),
    lire: vi.fn(async () => null),
    libre: vi.fn(async () => null),
    conserver: vi.fn(async () => {}),
  }
  return s satisfies Stockage
}

function fausseApi() {
  return {
    demander: vi.fn(async (id: string) => prep({ title_id: id })),
    preparation: vi.fn(async () => prep({ state: 'ready', size: 800, url: '/download/jeton', expires_at: new Date(NOW + 30 * JOUR).toISOString() })),
    renouveler: vi.fn(async (ids: string[]) => ({ expires_at: new Date(NOW + 30 * JOUR).toISOString(), items: ids.map((id) => ({ id, available: true })) })),
  }
}

describe('téléchargements : parcours sur l’appareil', () => {
  beforeEach(() => localStorage.clear())
  afterEach(() => vi.restoreAllMocks())

  it('prépare, télécharge puis rend le titre lisible, et le garde dans l’index', async () => {
    const s = fauxStockage()
    const api = fausseApi()
    const h = new HorsLigne(s, api, () => NOW)
    await h.ajouter(film('a'), '720p')
    expect(api.demander).toHaveBeenCalledWith('a', '720p', 0)
    expect(h.de('a')?.etat).toBe('preparation')
    await h.tour()
    expect(s.demarrer).toHaveBeenCalledWith(cleFichier('a'), expect.stringMatching(/\/download\/jeton$/), 800)
    expect(h.de('a')?.etat).toBe('telechargement')
    await h.tour()
    expect(h.de('a')).toMatchObject({ etat: 'pret', recu: 800, url: null })
    expect(h.lisibles.map((t) => t.id)).toEqual(['a'])
    expect(await h.source('a')).toBe(`blob:${cleFichier('a')}`)
    expect(new HorsLigne(s, api, () => NOW).charger().de('a')?.etat).toBe('pret')
    expect(await new HorsLigne(s, api, () => NOW + 31 * JOUR).charger().source('a')).toBeNull()
  })

  it('redemande un lien expiré et reprend le fichier là où il s’était arrêté', async () => {
    const s = fauxStockage()
    const api = fausseApi()
    const h = new HorsLigne(s, api, () => NOW)
    await h.ajouter(film('a'), '480p')
    s.demarrer.mockImplementationOnce((cle: string) => { s.etats.set(cle, { recu: 300, taille: null, enCours: false, erreur: 'HTTP 401' }) })
    await h.tour()
    await h.tour()
    expect(h.de('a')).toMatchObject({ etat: 'preparation', recu: 300 })
    await h.tour()
    await h.tour()
    expect(api.preparation).toHaveBeenCalledTimes(2)
    expect(s.demarrer).toHaveBeenCalledTimes(2)
    expect(h.de('a')?.etat).toBe('pret')
  })

  it('redemande une préparation retirée du serveur', async () => {
    const api = fausseApi()
    api.preparation.mockRejectedValueOnce(new ApiError(404, 'not_found', 'introuvable'))
    const h = new HorsLigne(fauxStockage(), api, () => NOW)
    await h.ajouter(film('a'), '720p')
    await h.tour()
    expect(api.demander).toHaveBeenCalledTimes(2)
  })

  it('retire les titres indisponibles, ou tout sans la permission, mais rien sans réseau', async () => {
    const s = fauxStockage()
    const api = fausseApi()
    localStorage.setItem(INDEX, JSON.stringify([telechargement({ id: 'a' }), telechargement({ id: 'b' })]))
    const h = new HorsLigne(s, api, () => NOW).charger()
    api.renouveler.mockResolvedValueOnce({ expires_at: 'X', items: [{ id: 'a', available: true }, { id: 'b', available: false }] })
    await h.renouveler()
    expect(h.liste.map((t) => [t.id, t.expire])).toEqual([['a', 'X']])
    expect(s.retirer).toHaveBeenCalledWith(cleFichier('b'))
    api.renouveler.mockRejectedValueOnce(new TypeError('Failed to fetch'))
    await h.renouveler()
    expect(h.liste.length).toBe(1)
    api.renouveler.mockRejectedValueOnce(new ApiError(403, 'forbidden', 'permission entracte:download requise'))
    await h.renouveler()
    expect(h.liste).toEqual([])
  })

  it('garde la position vue hors ligne et l’envoie à la reconnexion', async () => {
    const progress = vi.spyOn(filmsApi, 'progress').mockRejectedValueOnce(new TypeError('Failed to fetch')).mockResolvedValue(undefined)
    localStorage.setItem(INDEX, JSON.stringify([telechargement({ id: 'a' })]))
    const h = new HorsLigne(fauxStockage(), fausseApi(), () => NOW).charger()
    h.noterPosition('a', 1234)
    await h.synchroniser()
    expect(h.de('a')).toMatchObject({ position: 1234, aEnvoyer: true })
    await h.synchroniser()
    expect(progress).toHaveBeenLastCalledWith('a', 1234, 3600)
    expect(h.de('a')?.aEnvoyer).toBe(false)
  })
})

describe('téléchargements : fichier enregistré sur l’ordinateur', () => {
  beforeEach(() => localStorage.clear())

  it('nomme le fichier d’après le titre complet', () => {
    expect(lienFichier('/download/j', film('a', { title: 'Été & co' }))).toBe('/download/j?nom=%C3%89t%C3%A9%20%26%20co')
    expect(lienFichier('/download/j?x=1', film('a'))).toBe('/download/j?x=1&nom=Titre%20a')
  })

  it('attend la préparation puis ouvre le lien de téléchargement, sans rien garder sur l’appareil', async () => {
    const api = fausseApi()
    api.preparation.mockResolvedValueOnce(prep({ state: 'running', progress: 0.4 }))
    const ouvrir = vi.fn()
    const e = new Enregistrements(api, ouvrir)
    await e.ajouter(film('a'), '1080p', 1)
    expect(api.demander).toHaveBeenCalledWith('a', '1080p', 1)
    await e.tour()
    expect(e.de('a')?.avancement).toBe(0.4)
    expect(ouvrir).not.toHaveBeenCalled()
    await e.tour()
    expect(ouvrir).toHaveBeenCalledWith(expect.stringMatching(/\/download\/jeton\?nom=Titre%20a$/))
    expect(e.liste).toEqual([])
    expect(localStorage.getItem(INDEX)).toBeNull()
    e.arreter()
  })

  it('ouvre tout de suite un fichier déjà prêt et signale un échec', async () => {
    const api = fausseApi()
    const ouvrir = vi.fn()
    const e = new Enregistrements(api, ouvrir)
    api.demander.mockResolvedValueOnce(prep({ state: 'ready', size: 800, url: '/download/pret' }))
    await e.ajouter(film('a'), '720p')
    expect(ouvrir).toHaveBeenCalledWith(expect.stringMatching(/\/download\/pret\?nom=Titre%20a$/))
    api.demander.mockResolvedValueOnce(prep({ state: 'failed', error: 'ffmpeg' }))
    await e.ajouter(film('b'), '720p')
    expect(e.de('b')).toMatchObject({ erreur: 'ffmpeg', audio: 0 })
    e.arreter()
  })
})
