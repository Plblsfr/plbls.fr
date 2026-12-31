import { confirmation } from '@plbls/ui-svelte'
import { fireEvent, render } from '@testing-library/svelte'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { entracteApi } from './api'
import { router } from '$socle/lib/route.svelte'
import { notify } from '$socle/lib/ui'
import EntracteAdmin from './EntracteAdmin.svelte'
import type { ActivityHistoryItem, ActivitySystem, ActivityTasks, ActivityUsers } from './activite'
import type { ArrQueueItem, ArrRelease, ArrTitle } from './arr'
import type { EntracteRequest } from '$apps/entracte/entracte'
import type { EntracteStatus, IntroAdmin, IntroSeason } from './entracte'

const saison = (over: Partial<IntroSeason> = {}): IntroSeason => ({ number: 1, episodes: 13, found: 0, state: 'jamais', error: null, updated_at: null, ...over })
const etat = (over: Partial<IntroAdmin> = {}): IntroAdmin => ({
  mode: 'manuel', available: true,
  items: [
    { id: 'a', title: 'Les Veilleurs', year: 2019, seasons: [saison(), saison({ number: 2, episodes: 1 })] },
    { id: 'b', title: 'La Combe', year: null, seasons: [saison({ state: 'trouvee', found: 12, outros: 11, updated_at: '2026-11-01T10:00:00.000Z' }), saison({ number: 2, state: 'erreur', error: 'empreinte audio impossible pour 3 épisode(s) sur 3' })] },
    { id: 'c', title: 'Les Marées', year: 2021, seasons: [saison({ state: 'en_cours' })] },
  ],
  ...over,
})

const sain: EntracteStatus = {
  sync: [{ source: 'radarr', succeeded_at: '2026-11-01T10:00:00.000Z', attempted_at: null, error: null }, { source: 'sonarr', succeeded_at: null, attempted_at: null, error: null }],
  transcoding: { requested: 'auto', active: 'logiciel', message: null, running: 0 },
  configured: { radarr: true, sonarr: true, tmdb: true, push: true },
}

async function ouvrir(reponse: IntroAdmin = etat()) {
  vi.spyOn(entracteApi, 'adminRequests').mockResolvedValue({ items: [] })
  vi.spyOn(entracteApi, 'status').mockResolvedValue(sain)
  vi.spyOn(entracteApi, 'arrTitles').mockResolvedValue({ items: [], errors: [], services: { radarr: true, sonarr: true } })
  vi.spyOn(entracteApi, 'arrQueue').mockResolvedValue({ items: [], errors: [] })
  const liste = vi.spyOn(entracteApi, 'intros').mockResolvedValue(reponse)
  const vue = render(EntracteAdmin, { onglet: 'intros' })
    await vue.findByText('Les Veilleurs (2019)')
  return { vue, liste }
}
const ligne = (vue: Awaited<ReturnType<typeof ouvrir>>['vue'], titre: string) => vue.getByText(titre).closest('li.adm-intro')!
const tete = (li: Element) => li.querySelector('.adm-intro-tete')!
const boutons = (li: Element) => [...li.querySelectorAll('button')].map((b) => b.textContent?.trim())

describe('EntracteAdmin : intros', () => {
  afterEach(() => { confirmation.en?.resoudre({ ok: false, valeur: '' }); vi.restoreAllMocks(); router.remplacer('#/') })

  it('affiche le mode, les séries, leurs saisons et leurs états', async () => {
    const { vue } = await ouvrir()
    const mode = vue.getByRole('switch', { name: /Détection automatique/ }) as HTMLInputElement
    expect(mode.checked).toBe(false)
    const veilleurs = ligne(vue, 'Les Veilleurs (2019)')
    expect(veilleurs.textContent).toContain('Saison 1')
    expect(veilleurs.textContent).toContain('13 épisodes')
    expect(veilleurs.textContent).toContain('1 épisode')
    expect(veilleurs.textContent).toContain('Jamais analysée')
    expect(boutons(tete(veilleurs))).toEqual(['Analyser'])
    expect(vue.queryByRole('button', { name: 'Épisodes de la saison 1 de Les Veilleurs' })).toBeNull()
    const combe = ligne(vue, 'La Combe')
    const couvertures = [...combe.querySelectorAll('.adm-couverture')].map((c) => [c.textContent?.replace(/\s+/g, ' ').trim(), c.classList.contains('att')])
    expect(couvertures).toEqual([['Intro 12/13', true], ['Générique 11/13', true]])
    expect(combe.querySelector('[role="alert"]')!.textContent).toContain('empreinte audio impossible pour 3 épisode(s) sur 3')
    expect(boutons(tete(combe))).toEqual(['Tout réanalyser', 'Effacer'])
    const marees = ligne(vue, 'Les Marées (2021)')
    expect(marees.textContent).toContain('Analyse en cours')
    expect((tete(marees).querySelector('button') as HTMLButtonElement).disabled).toBe(true)
    expect((vue.getByRole('button', { name: 'Analyser la saison 1 de Les Marées' }) as HTMLButtonElement).disabled).toBe(true)
    expect(vue.queryByText(/L’outil d’analyse manque/)).toBeNull()
  })

  it('l’interrupteur change le mode puis recharge la liste', async () => {
    const { vue, liste } = await ouvrir()
    const regler = vi.spyOn(entracteApi, 'introMode').mockResolvedValue({ mode: 'automatique' })
    liste.mockResolvedValue(etat({ mode: 'automatique' }))
    await fireEvent.click(vue.getByRole('switch', { name: /Détection automatique/ }))
    expect(regler).toHaveBeenCalledWith('automatique')
    await vi.waitFor(() => expect(liste).toHaveBeenCalledTimes(2))
    await vi.waitFor(() => expect((vue.getByRole('switch', { name: /Détection automatique/ }) as HTMLInputElement).checked).toBe(true))
    await fireEvent.click(vue.getByRole('switch', { name: /Détection automatique/ }))
    expect(regler).toHaveBeenLastCalledWith('manuel')
  })

  it('« Analyser » met la série en file, une saison se relance seule', async () => {
    const { vue, liste } = await ouvrir()
    const analyser = vi.spyOn(entracteApi, 'introAnalyze').mockResolvedValue({ queued: 2 })
    await fireEvent.click(tete(ligne(vue, 'Les Veilleurs (2019)')).querySelector('button')!)
    expect(analyser).toHaveBeenCalledWith('a', undefined)
    await vi.waitFor(() => expect(liste).toHaveBeenCalledTimes(2))
    await fireEvent.click(tete(ligne(vue, 'La Combe')).querySelector('button')!)
    expect(analyser).toHaveBeenLastCalledWith('b', undefined)
    await vi.waitFor(() => expect(liste).toHaveBeenCalledTimes(3))
    await fireEvent.click(vue.getByRole('button', { name: 'Analyser la saison 2 de La Combe' }))
    expect(analyser).toHaveBeenLastCalledWith('b', 2)
  })

  it('« Épisodes » détaille l’intro et le générique de chaque épisode', async () => {
    const { vue } = await ouvrir()
    const detail = vi.spyOn(entracteApi, 'introDetail').mockResolvedValue({
      id: 'b',
      seasons: [{ number: 1, episodes: [
        { id: 'e1', number: 1, title: 'Le Col', duration: 2700, intro: { debut: 62, fin: 121.5 }, outro: { debut: 2295, fin: 2700 } },
        { id: 'e2', number: 2, title: 'La Crue', duration: 2640, intro: null, outro: null },
        { id: 'e3', number: 3, title: 'Le Gué', duration: 2700, intro: null, outro: { debut: 2660, fin: 2700 }, outro_estimated: true },
      ] }],
    })
    const bouton = vue.getByRole('button', { name: 'Épisodes de la saison 1 de La Combe' })
    expect(bouton.getAttribute('aria-expanded')).toBe('false')
    await fireEvent.click(bouton)
    expect(detail).toHaveBeenCalledWith('b')
    const lignes = await vue.findAllByRole('row')
    expect(lignes.map((l) => [...l.querySelectorAll('td')].map((c) => c.textContent?.replace(/\s+/g, ' ').trim()))).toEqual([
      [],
      ['1', 'Le Col', '1:02 → 2:01', '38:15 (85 %)', '45:00'],
      ['2', 'La Crue', 'Non trouvée', 'Non trouvé', '44:00'],
      ['3', 'Le Gué', 'Non trouvée', '44:20 (99 %) estimé', '45:00'],
    ])
    expect(bouton.getAttribute('aria-expanded')).toBe('true')
    await fireEvent.click(bouton)
    expect(vue.queryAllByRole('row')).toEqual([])
  })

  it('« Effacer » demande une confirmation avant d’effacer', async () => {
    const { vue, liste } = await ouvrir()
    const effacer = vi.spyOn(entracteApi, 'introClear').mockResolvedValue(undefined)
    await fireEvent.click(vue.getByRole('button', { name: 'Effacer les intros de La Combe' }))
    await vi.waitFor(() => expect(confirmation.en?.titre).toBe('Effacer les intros de « La Combe »'))
    confirmation.en!.resoudre({ ok: false, valeur: '' })
    await Promise.resolve()
    expect(effacer).not.toHaveBeenCalled()
    await fireEvent.click(vue.getByRole('button', { name: 'Effacer les intros de La Combe' }))
    await vi.waitFor(() => expect(confirmation.en).toBeTruthy())
    confirmation.en!.resoudre({ ok: true, valeur: '' })
    await vi.waitFor(() => expect(effacer).toHaveBeenCalledWith('b'))
    await vi.waitFor(() => expect(liste).toHaveBeenCalledTimes(2))
  })

  it('prévient quand Chromaprint manque et quand il n’y a aucune série', async () => {
    vi.spyOn(entracteApi, 'adminRequests').mockResolvedValue({ items: [] })
    vi.spyOn(entracteApi, 'status').mockResolvedValue(sain)
    vi.spyOn(entracteApi, 'intros').mockResolvedValue({ mode: 'automatique', available: false, items: [] })
    const vue = render(EntracteAdmin, { onglet: 'intros' })
        expect((await vue.findByText(/L’outil d’analyse manque/)).closest('[role=alert]')).toBeTruthy()
    expect(vue.getByText('Aucune série dans la bibliothèque.')).toBeTruthy()
    expect((vue.getByRole('switch', { name: /Détection automatique/ }) as HTMLInputElement).checked).toBe(true)
  })
})

describe('EntracteAdmin : état et demandes', () => {
  afterEach(() => { vi.restoreAllMocks(); router.remplacer('#/') })
  const film: ArrTitle = { service: 'radarr', id: 4, tmdb_id: 1, title: 'Le Règne', year: 2023, monitored: true, profile: 7, folder: '/films', status: 'released', size: 0, has_file: false }
  const enFile: ArrQueueItem = { service: 'radarr', id: 55, title_id: 4, tmdb_id: 1, title: 'Le Règne', year: 2023, episode: null, release: 'Le.Regne.1080p', quality: 'Bluray-1080p', indexer: 'i', client: 'c', protocol: 'torrent', size: 1024 ** 3, left: 0, progress: 62, state: 'downloading', messages: [], eta: null, importable: true }
  const release = (over: Partial<ArrRelease>): ArrRelease => ({ guid: 'g1', indexer_id: 2, title: 'Le.Regne.1080p.BluRay', indexer: 'i', protocol: 'torrent', quality: 'Bluray-1080p', languages: ['French'], formats: [], score: 80, size: 1024 ** 3, seeders: 12, leechers: 1, age: 3, approved: true, rejections: [], full_season: false, ...over })
  const arr = (titres: ArrTitle[] = [], file: ArrQueueItem[] = []) => {
    vi.spyOn(entracteApi, 'arrTitles').mockResolvedValue({ items: titres, errors: [], services: { radarr: true, sonarr: true } })
    return vi.spyOn(entracteApi, 'arrQueue').mockResolvedValue({ items: file, errors: [] })
  }
  const acceptee = (over: Partial<EntracteRequest> = {}) => {
    const d = demande({ state: 'acceptee', sent: true, ...over })
    vi.spyOn(entracteApi, 'status').mockResolvedValue(sain)
    vi.spyOn(entracteApi, 'adminRequests').mockImplementation(async (f) => ({ items: f.state === 'en_attente' ? [d] : [] }))
    return d
  }
  const demande = (over: Partial<EntracteRequest>): EntracteRequest => ({ id: 'd1', kind: 'movie', tmdb_id: 1, seasons: null, title: 'Le Règne', year: 2023, poster_url: null, state: 'en_attente', reason: null, created_at: '2026-11-15T10:00:00.000Z', updated_at: '2026-11-15T10:00:00.000Z', requesters: [{ name: 'chloe', joined_at: '' }], ...over })

  it('l’état des services est visible sans changer d’onglet, erreur comprise', async () => {
    arr()
    vi.spyOn(entracteApi, 'adminRequests').mockResolvedValue({ items: [] })
    vi.spyOn(entracteApi, 'status').mockResolvedValue({ ...sain, sync: [sain.sync[0], { source: 'sonarr', succeeded_at: null, attempted_at: null, error: 'connexion refusée' }] })
    const vue = render(EntracteAdmin, { onglet: 'demandes' })
    const etatServices = await vue.findByRole('region', { name: 'État des services' })
    await vi.waitFor(() => expect(etatServices.textContent).toContain('Radarr'))
    expect(etatServices.textContent).toContain('Joignable')
    expect(etatServices.textContent).toContain('connexion refusée')
    expect(etatServices.textContent).toContain('Conversion des vidéos')
    expect(vue.queryByRole('button', { name: 'État' })).toBeNull()
  })

  it('un envoi en échec remonte au-dessus des demandes avec « Renvoyer », sans doublon dans la liste', async () => {
    const echec = demande({ id: 'e1', title: 'En panne', state: 'acceptee', sent: false, send_error: 'dossier racine introuvable' })
    arr()
    vi.spyOn(entracteApi, 'status').mockResolvedValue(sain)
    vi.spyOn(entracteApi, 'adminRequests').mockImplementation(async (f) => ({ items: f.state === 'acceptee' ? [echec] : f.state === 'en_attente' ? [demande({})] : [echec, demande({})] }))
    const vue = render(EntracteAdmin, { onglet: 'demandes' })
    await vue.findByRole('heading', { name: 'Envoi en échec' })
    const ligneEchec = vue.getByText('En panne (2023)').closest('li')!
    expect(ligneEchec.textContent).toContain('dossier racine introuvable')
    expect([...ligneEchec.querySelectorAll('button')].map((b) => b.textContent?.trim())).toEqual(['Refuser', 'Renvoyer'])
    await fireEvent.click(vue.getByRole('button', { name: 'Toutes' }))
    await vi.waitFor(() => expect(vue.getAllByText('En panne (2023)')).toHaveLength(1))
    expect(vue.getByText('Le Règne (2023)')).toBeTruthy()
  })

  const reglages = { folders: [{ path: '/films', free: null }, { path: '/films-4k', free: null }], profiles: [{ id: 7, name: 'HD-1080p' }, { id: 9, name: 'Ultra-HD' }], tags: [{ id: 2, label: 'vf' }], defaults: { folder: '/films-4k', profile: 9, tags: [2], availability: null } }
  const ouvrirAcceptation = async (titres: ArrTitle[], reponse: Partial<EntracteRequest> = {}) => {
    arr(titres)
    vi.spyOn(entracteApi, 'status').mockResolvedValue(sain)
    vi.spyOn(entracteApi, 'adminRequests').mockImplementation(async (f) => ({ items: f.state === 'en_attente' ? [demande({})] : [] }))
    vi.spyOn(entracteApi, 'sendOptions').mockResolvedValue(reglages)
    const accepter = vi.spyOn(entracteApi, 'accept').mockResolvedValue(demande({ state: 'acceptee', sent: true, ...reponse }))
    const vue = render(EntracteAdmin, { onglet: 'demandes' })
    await fireEvent.click(await vue.findByRole('button', { name: 'Accepter…' }))
    const profil = await vue.findByRole('combobox', { name: 'Profil de qualité' }) as HTMLSelectElement
    return { vue, accepter, profil }
  }

  it('accepter un titre déjà dans Radarr part de ses réglages et n’envoie que les changements', async () => {
    const { vue, accepter, profil } = await ouvrirAcceptation([{ ...film, tags: [] }])
    expect(profil.selectedOptions[0].textContent).toBe('HD-1080p')
    expect((vue.getByRole('combobox', { name: 'Emplacement' }) as HTMLSelectElement).selectedOptions[0].textContent).toBe('/films')
    expect((vue.getByRole('checkbox', { name: 'vf' }) as HTMLInputElement).checked).toBe(false)
    expect(vue.getByText(/déjà dans Radarr : voici ses réglages actuels/)).toBeTruthy()
    await fireEvent.change(profil, { target: { value: profil.options[1].value } })
    await fireEvent.click(vue.getByRole('button', { name: 'Accepter et envoyer à Radarr' }))
    await vi.waitFor(() => expect(accepter).toHaveBeenCalledWith('d1', { profile: 9 }))
  })

  it('un titre qui a déjà des fichiers garde son emplacement, et l’écran le dit', async () => {
    const dire = vi.spyOn(notify, 'fail').mockImplementation(() => {})
    const { vue, accepter } = await ouvrirAcceptation([{ ...film, has_file: true }], { folder_kept: true })
    expect(vue.queryByRole('combobox', { name: 'Emplacement' })).toBeNull()
    expect(vue.getByText(/son emplacement ne se change que dans Radarr/)).toBeTruthy()
    await fireEvent.click(vue.getByRole('button', { name: 'Accepter et envoyer à Radarr' }))
    await vi.waitFor(() => expect(accepter).toHaveBeenCalledWith('d1', {}))
    await vi.waitFor(() => expect(dire).toHaveBeenCalledWith(expect.stringContaining('son emplacement n’a pas été changé')))
  })

  it('une demande acceptée montre l’avancement de son téléchargement', async () => {
    acceptee()
    arr([film], [enFile])
    const vue = render(EntracteAdmin, { onglet: 'demandes' })
    const barre = await vue.findByRole('progressbar', { name: 'Téléchargement de Le Règne' })
    expect(barre.getAttribute('aria-valuenow')).toBe('62')
    const ligne = vue.getByText('Le Règne (2023)').closest('li')!
    expect(ligne.textContent).toContain('Bluray-1080p · 1 Go · téléchargement')
    expect(ligne.textContent).toContain('Téléchargement')
    expect(vue.queryByRole('button', { name: 'Choisir une version…' })).toBeNull()
  })

  it('sans téléchargement, la recherche se relance ou une release se choisit à la main', async () => {
    acceptee()
    const file = arr([film])
    const chercher = vi.spyOn(entracteApi, 'arrSearch').mockResolvedValue(undefined)
    const lister = vi.spyOn(entracteApi, 'arrReleases').mockResolvedValue({ items: [release({}), release({ guid: 'g2', title: 'Le.Regne.2160p', approved: false, rejections: ['Hors profil'] })] })
    const recuperer = vi.spyOn(entracteApi, 'arrGrab').mockResolvedValue(undefined)
    const vue = render(EntracteAdmin, { onglet: 'demandes' })
    await fireEvent.click(await vue.findByRole('button', { name: 'Relancer la recherche' }))
    await vi.waitFor(() => expect(chercher).toHaveBeenCalledWith('radarr', { title: 4 }))
    await fireEvent.click(vue.getByRole('button', { name: 'Choisir une version…' }))
    await vue.findByText('Le.Regne.1080p.BluRay')
    expect(lister).toHaveBeenCalledWith({ service: 'radarr', title: 4, label: 'Le Règne (2023)' })
    expect(vue.getByText('Refusée par Radarr.')).toBeTruthy()
    expect(vue.getByText('Hors profil')).toBeTruthy()
    expect(vue.getByRole('button', { name: 'Prendre quand même Le.Regne.2160p' })).toBeTruthy()
    const avant = file.mock.calls.length
    await fireEvent.click(vue.getByRole('button', { name: 'Télécharger Le.Regne.1080p.BluRay' }))
    await vi.waitFor(() => expect(recuperer).toHaveBeenCalledWith('radarr', expect.objectContaining({ guid: 'g1', indexer_id: 2 })))
    await vue.findByText('Envoyée')
    expect(file.mock.calls.length).toBeGreaterThan(avant)
    await fireEvent.click(vue.getByRole('button', { name: 'Retour' }))
    expect(await vue.findByRole('heading', { name: 'Demandes' })).toBeTruthy()
  })

  it('la file se retire, avec ou sans autre version', async () => {
    acceptee()
    arr([film], [{ ...enFile, state: 'blocked', messages: ['No files found are eligible for import'] }])
    const retirer = vi.spyOn(entracteApi, 'arrRemove').mockResolvedValue(undefined)
    const vue = render(EntracteAdmin, { onglet: 'demandes' })
    await fireEvent.click(await vue.findByRole('button', { name: 'Voir le téléchargement' }))
    expect(location.hash).toBe('#/entracte/telechargements')
    await vue.rerender({ onglet: 'telechargements' })
    const ligne = (await vue.findByText('Le.Regne.1080p')).closest('li')!
    expect(ligne.querySelector('[role="alert"]')!.textContent).toContain('Aucun fichier à importer dans ce téléchargement.')
    expect([...ligne.querySelectorAll('button')].map((b) => b.textContent?.trim())).toEqual(['Importer à la main…', 'Chercher une autre version', 'Supprimer', 'Gérer'])
    await fireEvent.click(vue.getByRole('button', { name: 'Chercher une autre version' }))
    await vi.waitFor(() => expect(confirmation.en?.titre).toBe('Chercher une autre version de « Le Règne (2023) » ?'))
    confirmation.en!.resoudre({ ok: true, valeur: '' })
    await vi.waitFor(() => expect(retirer).toHaveBeenCalledWith('radarr', 55, { blocklist: true, search: true }))
  })
})

describe('EntracteAdmin : activité', () => {
  afterEach(() => { confirmation.en?.resoudre({ ok: false, valeur: '' }); vi.restoreAllMocks(); router.remplacer('#/') })

  const alice = { sub: 'sub-alice', name: 'Alice' }
  const taches = (over: Partial<ActivityTasks> = {}): ActivityTasks => ({
    streams: [
      { id: 'f1', user: alice, title: { id: 'a', name: 'Le Règne' }, mode: 'hls', transcode: 3 },
      { id: 'f2', user: { sub: 'sub-bob', name: 'Bob' }, title: { id: 'b', name: 'La Combe · S1 E2 · Retour' }, mode: 'direct', transcode: null },
    ],
    transcodes: [{ id: 3, title: { id: 'a', name: 'Le Règne' }, description: 'source hevc, réencodage cpu, 720p', copy: false, height: 720, started_at: new Date().toISOString(), from: 0, covered: 1800, duration: 7200, viewers: [alice], cpu: 287.4, memory: 300 * 1024 ** 2 }],
    limits: { transcodes: 4, threads: 3, speed: 2 },
    cpu: 60,
    ...over,
  })
  const systeme: ActivitySystem = {
    cpu: { percent: 93, cores: 6, load: [5.2, 4, 3] },
    memory: { total: 8 * 1024 ** 3, available: 4 * 1024 ** 3 },
    container: { cpus: null, memory_limit: null, memory_used: null },
    disks: [{ name: 'medias', total: 100, used: 50, available: 50 }],
    transcoding_dir: 0,
  }
  const utilisateurs: ActivityUsers = {
    active_minutes: 5, retention_days: 90,
    items: [
      { sub: 'sub-alice', name: 'Alice', first_seen: '2026-11-01T10:00:00.000Z', last_seen: new Date().toISOString(), requests: 120, playbacks: 4, downloads: 0, active: true, streams: 1 },
      { sub: 'sub-dora', name: 'Dora', first_seen: '2026-11-01T10:00:00.000Z', last_seen: '2026-11-20T10:00:00.000Z', requests: 9, playbacks: 0, downloads: 2, active: false, streams: 0 },
    ],
  }
  const historique: ActivityHistoryItem[] = [
    { id: 'h1', title: { id: 'c', name: 'Les Marées' }, size: 4.5 * 1024 ** 3, requested_at: '2026-11-20T10:00:00.000Z', user: { sub: 'sub-dora', name: 'Dora' } },
  ]

  async function activite(t = taches()) {
    vi.spyOn(entracteApi, 'adminRequests').mockResolvedValue({ items: [] })
    vi.spyOn(entracteApi, 'status').mockResolvedValue(sain)
    vi.spyOn(entracteApi, 'arrTitles').mockResolvedValue({ items: [], errors: [], services: { radarr: true, sonarr: true } })
    vi.spyOn(entracteApi, 'arrQueue').mockResolvedValue({ items: [], errors: [] })
    const lister = vi.spyOn(entracteApi, 'activityTasks').mockResolvedValue(t)
    vi.spyOn(entracteApi, 'activitySystem').mockResolvedValue(systeme)
    vi.spyOn(entracteApi, 'activityUsers').mockResolvedValue(utilisateurs)
    const histo = vi.spyOn(entracteApi, 'activityHistory').mockResolvedValue({ items: historique })
    const vue = render(EntracteAdmin, { onglet: 'activite' })
        await vue.findByRole('heading', { name: 'En cours' })
    await vi.waitFor(() => expect(lister).toHaveBeenCalled())
    return { vue, lister, histo }
  }

  it('montre la charge, les tâches, les utilisateurs et l’historique', async () => {
    const { vue } = await activite()
    await vue.findByLabelText('Tâches en cours')
    const cpu = vue.getByRole('progressbar', { name: 'Processeur' })
    expect(cpu.getAttribute('aria-valuenow')).toBe('93')
    expect(cpu.closest('.adm-carte')!.classList.contains('erreur')).toBe(true)
    expect(vue.getByRole('progressbar', { name: 'Mémoire' }).getAttribute('aria-valuenow')).toBe('50')
    expect(vue.getByText('Conversions en cours : 1 sur 4')).toBeTruthy()
    const lignes = [...vue.getByLabelText('Tâches en cours').querySelectorAll('li')]
    expect(lignes.map((l) => l.querySelector('strong')!.textContent)).toEqual(['Le Règne', 'La Combe · S1 E2 · Retour'])
    expect(lignes[0].textContent).toContain('Lecture · 720p · Alice')
    expect(lignes[0].textContent).toContain('287 %')
    expect(lignes[0].textContent).toContain('300 Mo')
    expect(vue.getByRole('progressbar', { name: 'Conversion de Le Règne' }).getAttribute('aria-valuenow')).toBe('25')
    expect(lignes[1].textContent).toContain('Lecture directe, sans conversion · Bob')
    expect(lignes[1].querySelector('button')).toBeNull()
    expect(vue.getByText('1 actif dans les 5 dernières minutes · gardé 90 jours')).toBeTruthy()
    const alice = vue.getByRole('cell', { name: /Alice/ }).closest('tr')!
    expect([...alice.querySelectorAll('td')].map((c) => c.textContent?.trim())).toEqual(['Alice regarde (actif)', 'à l’instant', '4', '0', '120'])
    const telecharge = (await vue.findByText('Les Marées')).closest('li')!
    expect(telecharge.textContent).toContain('Dora')
    expect(telecharge.textContent).toContain('4,5 Go')
  })

  it('ne compte face à la limite que les réencodages en cours, ni les recopies ni les conversions finies', async () => {
    const [encours] = taches().transcodes
    const { vue } = await activite(taches({
      transcodes: [encours, { ...encours, id: 4, copy: true }, { ...encours, id: 5, cpu: null, memory: null }],
      limits: { transcodes: 2, threads: 3, speed: 2 },
    }))
    expect((await vue.findByLabelText('Tâches en cours')).querySelectorAll('li').length).toBe(4)
    expect(vue.getByText('Conversions en cours : 1 sur 2')).toBeTruthy()
  })

  it('arrête une conversion après confirmation', async () => {
    const { vue, lister } = await activite()
    await vue.findByLabelText('Tâches en cours')
    const arreter = vi.spyOn(entracteApi, 'activityStopTranscode').mockResolvedValue(undefined)
    await fireEvent.click(vue.getByRole('button', { name: 'Arrêter la conversion de Le Règne' }))
    await vi.waitFor(() => expect(confirmation.en?.titre).toBe('Arrêter la conversion de « Le Règne » ?'))
    expect(confirmation.en!.message).toContain('La lecture de Alice s’arrête.')
    confirmation.en!.resoudre({ ok: false, valeur: '' })
    await vi.waitFor(() => expect(confirmation.en).toBeFalsy())
    expect(arreter).not.toHaveBeenCalled()
    await fireEvent.click(vue.getByRole('button', { name: 'Arrêter la conversion de Le Règne' }))
    await vi.waitFor(() => expect(confirmation.en?.titre).toBe('Arrêter la conversion de « Le Règne » ?'))
    lister.mockResolvedValue(taches({ transcodes: [], streams: [] }))
    confirmation.en!.resoudre({ ok: true, valeur: '' })
    await vi.waitFor(() => expect(arreter).toHaveBeenCalledWith(3))
    await vi.waitFor(() => expect(vue.queryByText('Le Règne')).toBeNull())
  })

  it('filtre l’historique par personne', async () => {
    const { vue, histo } = await activite()
    await vi.waitFor(() => expect(histo).toHaveBeenCalledWith(''))
    const choix = (await vue.findByLabelText('Personne')) as HTMLSelectElement
    await vi.waitFor(() => expect(choix.options.length).toBe(3))
    await fireEvent.change(choix, { target: { value: 'sub-dora' } })
    await vi.waitFor(() => expect(histo).toHaveBeenLastCalledWith('sub-dora'))
  })

  it('rien en cours', async () => {
    const { vue } = await activite(taches({ streams: [], transcodes: [] }))
    await vue.findByText('Rien ne tourne en ce moment.')
    expect(vue.queryByLabelText('Tâches en cours')).toBeNull()
  })
})
