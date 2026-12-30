import { describe, expect, it, vi } from 'vitest'
import { avancementPartage, connexionTexte, objectifTexte, finEstimee, partageTexte, ratioTexte, resumeTorrent, seedingTime, sheetGroups, sheetText, type Sheet, depositComplete, depositState, invalidFiles, matchFiles, eta, etatCopie, filtrer, genreDe, grouper, groupCounts, objectifDe, parLots, partsDisque, disqueDe, trier, limitBytes, limitInput, percent, torrentLabel, torrentState, bytes, indexerState, problems, serviceState, sortIndexers, speed, type Deposit, type DepositFile, type Downloads, type Indexer, type RegieStatus, type Service, type Space, type Torrent } from './regie'
import { Suivi, envoyerFichier } from './regie.svelte'
import { ApiError } from '../../lib/api'

const service = (s: Partial<Service>): Service => ({ key: 'radarr', kind: 'radarr', name: 'Radarr', role: 'Films', configured: true, reachable: true, version: '5.0.0', error: null, alerts: [], ...s })
const indexer = (i: Partial<Indexer>): Indexer => ({ id: 1, name: 'A', enabled: true, protocol: 'torrent', privacy: 'private', failing: false, disabled_until: null, last_failure: null, ...i })

describe('régie', () => {
  it('résume l’état d’un service par son pire signal', () => {
    expect(serviceState(service({}))).toEqual({ label: 'Marche, 5.0.0', tone: 'ok' })
    expect(serviceState(service({ configured: false, reachable: false })).label).toBe('À compléter')
    expect(serviceState(service({ reachable: false, error: 'injoignable' }))).toEqual({ label: 'Injoignable', tone: 'dgr' })
    expect(serviceState(service({ alerts: [{ level: 'warning', source: 'x', message: 'm' }] })).tone).toBe('att')
    expect(serviceState(service({ alerts: [{ level: 'warning', source: 'x', message: 'm' }, { level: 'error', source: 'y', message: 'n' }] })).tone).toBe('dgr')
    expect(serviceState(service({ alerts: [{ level: 'notice', source: 'x', message: 'm' }] })).tone).toBe('ok')
    expect(serviceState(service({ error: 'file : HTTP 500' })).tone).toBe('att')
  })

  it('classe les indexeurs : en panne, actifs, désactivés', () => {
    const tries = sortIndexers([indexer({ id: 1, name: 'Zèbre' }), indexer({ id: 2, name: 'Éteint', enabled: false, failing: true }), indexer({ id: 3, name: 'Panne', failing: true }), indexer({ id: 4, name: 'Alpha' })])
    expect(tries.map((i) => i.name)).toEqual(['Panne', 'Alpha', 'Zèbre', 'Éteint'])
    expect(indexerState(tries[0]).label).toBe('En panne')
    expect(indexerState(tries[3]).label).toBe('Désactivé')
  })

  it('formate tailles et débits', () => {
    expect(bytes(null)).toBe('')
    expect(bytes(-1)).toBe('')
    expect(bytes(512)).toBe('512 o')
    expect(bytes(1536)).toBe('1,5 Ko')
    expect(bytes(250 * 1024 ** 3)).toBe('250 Go')
    expect(bytes(3 * 1024 ** 4)).toBe('3 To')
    expect(speed(0)).toBe('0 o/s')
    expect(speed(2048)).toBe('2 Ko/s')
  })

  it('compte ce qui demande une action', () => {
    const etat: RegieStatus = {
      services: [service({}), service({ key: 'sonarr', reachable: false })],
      indexers: [indexer({ failing: true }), indexer({ id: 2, enabled: false, failing: true })],
      disks: [{ service: 'radarr', path: '/films', free: 1, accessible: true }, { service: 'sonarr', path: '/series', free: null, accessible: false }],
      queue: [{ service: 'radarr', id: 7, title: 'x', level: 'warning', state: null, messages: [] }],
    }
    expect(problems(etat)).toBe(4)
    expect(problems(etat, 2)).toBe(6)
  })

  it('un indexeur en panne compte pour un, même quand un service le répète dans une alerte', () => {
    const alerte = { level: 'warning' as const, source: 'IndexerStatusCheck', message: 'Indexers unavailable due to failures: Alpha' }
    const etat: RegieStatus = { services: [service({ key: 'prowlarr', alerts: [alerte] })], indexers: [indexer({ name: 'Alpha', failing: true })], disks: [], queue: [] }
    expect(problems(etat)).toBe(1)
    expect(problems({ ...etat, indexers: [] })).toBe(1)
  })

  const torrent = (t: Partial<Torrent>): Torrent => ({ hash: 'a'.repeat(40), name: 'Film.2024.1080p', state: 'downloading', progress: 0.5, size: 1, download_speed: 0, upload_speed: 0, eta: 0, ratio: 0, category: '', tags: [], added_at: 0, seeds: 0, peers: 0, download_limit: 0, upload_limit: 0, title: null, ...t })

  it('range les états de qBittorrent 4 et 5 dans les mêmes groupes', () => {
    expect(torrentState('pausedDL').group).toBe('stopped')
    expect(torrentState('stoppedUP')).toEqual({ group: 'stopped', label: 'Terminé, suspendu', tone: '' })
    expect(torrentState('stalledUP').group).toBe('seeding')
    expect(torrentState('missingFiles').tone).toBe('dgr')
    expect(torrentState('checkingResumeData').group).toBe('checking')
    expect(torrentState('nouveau').label).toBe('nouveau')
    const liste = ['downloading', 'stalledUP', 'stoppedDL', 'error'].map((state, i) => torrent({ hash: String(i), name: `n${i}`, size: i + 1, state }))
    expect(groupCounts(grouper(liste))).toEqual({ downloading: 1, seeding: 1, stopped: 1, checking: 0, error: 1 })
  })

  it('nomme un torrent par son titre rattaché et le filtre', () => {
    const libre = torrent({ name: 'Ubuntu.iso', category: 'divers', tags: ['linux'] })
    const lie = torrent({ hash: 'b'.repeat(40), state: 'stalledUP', title: { service: 'sonarr', title: 'La Série', detail: 'S01E02 · Pilote' } })
    expect(torrentLabel(libre)).toEqual({ title: 'Ubuntu.iso', sub: '' })
    expect(torrentLabel(lie)).toEqual({ title: 'La Série · S01E02 · Pilote', sub: 'Sonarr · Film.2024.1080p' })
    const titres = grouper([{ ...libre, size: 5 }, { ...lie, size: 9 }])
    const noms = (f: Parameters<typeof filtrer>[1]) => filtrer(titres, f).map((t) => t.principal.name)
    expect(noms({})).toHaveLength(2)
    expect(noms({ q: 'série pilote' })).toEqual([lie.name])
    expect(noms({ q: 'LINUX' })).toEqual([libre.name])
    expect(noms({ genre: 'serie' })).toEqual([lie.name])
    expect(noms({ genre: 'serie', q: 'ubuntu' })).toEqual([])
  })

  it('résume un torrent sur deux lignes : état, tracker, ratio et partage', () => {
    const midi = new Date(2026, 10, 29, 12, 0)
    expect(finEstimee(0, midi)).toBe('')
    expect(finEstimee(3120, midi)).toBe('fin vers 12 h 52')
    expect(finEstimee(90_000, midi)).toBe('fin dans 1 j 1 h')
    expect(resumeTorrent(torrent({ progress: 0.62, eta: 3120 }), midi)).toEqual({ texte: '62 % · fin vers 12 h 52', alerte: false })
    expect(resumeTorrent(torrent({ state: 'stalledDL', progress: 0.1 }), midi).texte).toBe('En attente de sources · 10 %')
    expect(resumeTorrent(torrent({ state: 'error', progress: 0.91 }), midi)).toEqual({ texte: 'En erreur à 91 %', alerte: true })
    expect(resumeTorrent(torrent({ state: 'uploading', progress: 1, upload_speed: 2048 }), midi).texte).toBe('En partage · ↑ 2 Ko/s')
    expect(resumeTorrent(torrent({ state: 'stoppedUP', progress: 1 }), midi).texte).toBe('Terminé, suspendu')
    const partage = torrent({ state: 'stalledUP', progress: 1, ratio: 1.484, ratio_limit: 2, seeding_time: 273_600, seeding_time_limit: 604_800 })
    expect(ratioTexte(partage)).toBe('1,48 sur 2')
    expect(ratioTexte(torrent({ ratio: 0.04 }))).toBe('0,04')
    expect(partageTexte(partage)).toBe('3 j 4 h sur 7 j')
    expect(partageTexte(torrent({ progress: 0.5 }))).toBe('pas encore')
    expect(partageTexte(torrent({ progress: 1, seeding_time: 10 }))).toBe('moins d’une minute')
    expect(objectifTexte(partage)).toBe('ratio 2 ou 7 j')
    expect(objectifTexte(torrent({}))).toBe('')
    expect(connexionTexte('firewalled')).toBe('derrière un pare-feu')
    expect(connexionTexte('autre')).toBe('inconnue')
    expect(avancementPartage(partage)).toBeCloseTo(0.742, 3)
    expect(avancementPartage(torrent({ progress: 1, ratio: 3, ratio_limit: 2 }))).toBe(1)
    expect(avancementPartage(torrent({ progress: 1 }))).toBe(1)
expect(filtrer(grouper([torrent({ tracker: 'tracker.exemple.fr' }), torrent({ hash: 'c'.repeat(40), name: 'x', size: 7 })]), { q: 'exemple' })).toHaveLength(1)
  })

  it('réunit les cross-seeds d’un même contenu et cumule leur partage', () => {
    const t = (hash: string, plus: Partial<Torrent>) => torrent({ hash, progress: 1, state: 'stalledUP', ...plus })
    const original = t('a', { name: 'Le.Film.2021.1080p', size: 100, ratio: 2, uploaded: 200, tracker: 'alpha.fr', added_at: 5, category: 'radarr', title: { service: 'radarr', title: 'Le Film (2021)', detail: null } })
    const memeTaille = t('b', { name: 'Autre nom', size: 100, ratio: 0.5, uploaded: 50, tracker: 'beta.fr', added_at: 9, state: 'error' })
    const memeNom = t('c', { name: 'le film 2021 1080p.mkv', size: 90, tracker: 'gamma.fr', added_at: 7 })
    const seul = t('d', { name: 'Seul', size: 0 })
    const titres = grouper([memeNom, memeTaille, seul, original])
    expect(titres.map((x) => x.torrents.length)).toEqual([3, 1])
    expect(titres[0]).toMatchObject({ cle: 'a', nom: 'Le Film (2021)', genre: 'film', groupe: 'error', size: 100, uploaded: 250, ratio: 2.5, trackers: ['alpha.fr', 'beta.fr', 'gamma.fr'] })
    expect(grouper([t('e', { name: 'x', size: 0 }), t('f', { name: 'y', size: 0 })])).toHaveLength(2)
    expect(filtrer(titres, { tracker: 'beta.fr' })).toHaveLength(1)
    expect(trier(titres, 'ratio').map((x) => x.cle)).toEqual(['d', 'a'])
    expect(trier(titres, '').map((x) => x.cle)).toEqual(['a', 'd'])
  })

  it('range par type et par objectif de partage', () => {
    expect(genreDe({ title: null, category: 'tv-sonarr' })).toBe('serie')
    expect(genreDe({ title: null, category: 'divers' })).toBe('autre')
    expect(objectifDe(torrent({ progress: 1 }))).toBe('')
    expect(objectifDe(torrent({ progress: 1, ratio: 2, ratio_limit: 2 }))).toBe('atteint')
    expect(objectifDe(torrent({ progress: 1, ratio: 1, ratio_limit: 2 }))).toBe('encours')
    expect(filtrer(grouper([torrent({ progress: 1 })]), { objectif: 'aucun' })).toHaveLength(1)
    expect(etatCopie(torrent({ state: 'checkingUP', progress: 0.62 }))).toEqual({ texte: 'vérification 62 %', ton: 'att' })
    expect(etatCopie(torrent({ state: 'stalledUP', progress: 1, ratio: 2.4 }))).toEqual({ texte: 'ratio 2,4', ton: '' })
  })

  it('découpe la place prise et retrouve le disque de qBittorrent', () => {
    const d: Space = { path: '/data', total: 1000, free: 400, parts: [{ service: 'radarr', size: 300 }, { service: 'sonarr', size: 200 }] }
    expect(partsDisque(d).map((p) => [p.nom, p.taille])).toEqual([['Films', 300], ['Séries', 200], ['Autre', 100]])
    expect(partsDisque({ ...d, free: 600 }).map((p) => p.nom)).toEqual(['Films', 'Séries'])
    expect(disqueDe([d], 405)).toBe(d)
    expect(disqueDe([d], 500)).toBeUndefined()
    expect(disqueDe([d], null)).toBeUndefined()
  })

  it('envoie les actions par lots de 200', async () => {
    const lots: number[] = []
    await parLots(Array.from({ length: 450 }, String), async (l) => { lots.push(l.length) })
    expect(lots).toEqual([200, 200, 50])
  })

  it('formate durée restante, pourcentage et limites', () => {
    expect(eta(8_640_000)).toBe('')
    expect(eta(0)).toBe('')
    expect(eta(30)).toBe('< 1 min')
    expect(eta(600)).toBe('10 min')
    expect(eta(3900)).toBe('1 h 05')
    expect(eta(90_000)).toBe('1 j 1 h')
    expect(seedingTime(undefined)).toBe('')
    expect(seedingTime(59)).toBe('')
    expect(seedingTime(2700)).toBe('45 min')
    expect(seedingTime(11_100)).toBe('3 h 05')
    expect(seedingTime(187_200)).toBe('2 j 4 h')
    expect(percent(0.9999)).toBe('99,9 %')
    expect(percent(1)).toBe('100 %')
    expect(limitBytes('')).toBe(0)
    expect(limitBytes('1,5')).toBe(1536)
    expect(limitBytes('abc')).toBeNull()
    expect(limitBytes('-1')).toBeNull()
    expect(limitInput(0)).toBe('')
    expect(limitInput(2048)).toBe('2')
  })

  it('enchaîne les lectures avec la dernière version, garde la liste sur une erreur de qBittorrent et s’arrête', async () => {
    const appels: (number | undefined)[] = []
    const reponses: (Downloads | Error)[] = [
      { version: 1, torrents: [torrent({})], error: null },
      new Error('réseau coupé'),
      { version: 2, error: 'injoignable' },
    ]
    let fin = () => {}
    const fini = new Promise<void>((r) => (fin = r))
    const pauses: number[] = []
    const suivi = new Suivi(async (since) => {
      appels.push(since)
      const r = reponses.shift()
      if (!r) { suivi.stop(); fin(); throw new ApiError(0, 'timeout', 'fin') }
      if (r instanceof Error) throw r
      return r
    }, async (ms) => { pauses.push(ms) })
    suivi.start()
    await fini
    expect(appels).toEqual([undefined, 1, 1, 2])
    expect(pauses).toEqual([1000])
    expect(suivi.data?.version).toBe(2)
    expect(suivi.data?.torrents).toHaveLength(1)
    expect(suivi.data?.error).toBe('injoignable')
  })

  it('arrête le suivi quand la permission est refusée', async () => {
    let appels = 0
    const suivi = new Suivi(async () => { appels++; throw new ApiError(403, 'forbidden', 'permission regie:admin requise') })
    suivi.start()
    await vi.waitFor(() => expect(suivi.failed).toBe('permission regie:admin requise'))
    expect(appels).toBe(1)
  })

  const attendu = (index: number, path: string, size: number, plus: Partial<DepositFile> = {}): DepositFile => ({ index, path, size, received: 0, valid: null, ...plus })
  const depot = (d: Partial<Deposit>): Deposit => ({ id: 'a'.repeat(40), name: 'Film.2024', state: 'upload', created_at: 0, tracker: null, private: true, size: 8, received: 0, files: [attendu(0, 'Film.2024/film.mkv', 5), attendu(1, 'Film.2024/Subs/fr.srt', 3)], imported: [], error: null, ...d })

  it('associe les fichiers choisis à ceux du torrent par la taille, puis par le chemin', () => {
    const fichiers = [attendu(0, 'Serie/S01/E01.mkv', 100), attendu(1, 'Serie/S01/E02.mkv', 100), attendu(2, 'Serie/S01/info.nfo', 7), attendu(3, 'Serie/S01/autre.txt', 9)]
    const liens = matchFiles(fichiers, [
      { name: 'E02.mkv', size: 100, path: 'Mes séries/S01/E02.mkv' },
      { name: 'renomme.nfo', size: 7 },
      { name: 'E01.mkv', size: 100, path: 'Mes séries/S01/E01.mkv' },
      { name: 'autre.txt', size: 8 },
    ])
    expect([...liens]).toEqual([[0, 2], [1, 0], [2, 1]])
    expect(matchFiles(fichiers.slice(0, 2), [{ name: 'x.mkv', size: 100 }]).size).toBe(0)
    expect(matchFiles([attendu(0, 'seul.mkv', 4)], [{ name: 'Autre nom.mkv', size: 4 }]).get(0)).toBe(0)
  })

  it('résume l’état d’un dépôt', () => {
    expect(depositState(depot({})).label).toBe('Fichiers attendus')
    const recu = depot({ received: 8, files: [attendu(0, 'a', 5, { received: 5 }), attendu(1, 'b', 3, { received: 3 })] })
    expect(depositState(recu)).toEqual({ label: 'Prêt à vérifier', tone: 'info' })
    expect(depositComplete(recu)).toBe(true)
    expect(depositComplete(depot({}))).toBe(false)
    const ko = depot({ state: 'mismatch', files: [attendu(0, 'a', 5, { received: 5, valid: 1 }), attendu(1, 'b', 3, { received: 3, valid: 0.4 })] })
    expect(depositState(ko).tone).toBe('dgr')
    expect(invalidFiles(ko).map((f) => f.index)).toEqual([1])
    expect(depositState(depot({ state: 'seeding' })).label).toBe('En partage')
  })

  it('envoie un fichier par morceaux, reprend à la position du serveur et retente une coupure', async () => {
    const fichier = new Blob(['0123456789'])
    const appels: [number, number, boolean][] = []
    const suivis: number[] = []
    let coupe = true
    await envoyerFichier(fichier, 2, async (offset, morceau, reset) => {
      appels.push([offset, morceau.size, reset])
      if (offset === 2) throw new ApiError(409, 'bad_offset', 'position inattendue', { received: 4 })
      if (offset === 8 && coupe) { coupe = false; throw new TypeError('réseau') }
      return { received: offset + morceau.size }
    }, (r) => suivis.push(r), { taille: 4, pause: async () => {} })
    expect(appels).toEqual([[2, 4, false], [4, 4, false], [8, 2, false], [8, 2, false]])
    expect(suivis).toEqual([4, 8, 8, 10])
    expect(appels.every(([, taille]) => taille <= 4)).toBe(true)
  })

  it('attend le réseau sans abandonner, puis va au bout', async () => {
    let coupures = 8
    const attentes: boolean[] = []
    const pauses: number[] = []
    let recu = 0
    await envoyerFichier(new Blob(['abc']), 0, async (offset, morceau) => {
      if (coupures-- > 0) throw new ApiError(0, 'network', 'Connexion au serveur impossible.')
      return { received: offset + morceau.size }
    }, (r) => (recu = r), { pause: async (ms) => { pauses.push(ms) }, attente: (oui) => attentes.push(oui) })
    expect(recu).toBe(3)
    expect(Math.max(...pauses)).toBe(15_000)
    expect(attentes.at(-1)).toBe(false)
    await expect(envoyerFichier(new Blob(['abc']), 0, async () => { throw new ApiError(500, 'internal', 'disque plein') }, () => {}, { pause: async () => {} })).rejects.toThrow('disque plein')
  })

  it('remplace un fichier depuis le début et s’arrête sur un refus', async () => {
    const appels: [number, boolean][] = []
    await envoyerFichier(new Blob(['abcdef']), 6, async (offset, morceau, reset) => { appels.push([offset, reset]); return { received: offset + morceau.size } }, () => {}, { taille: 4, remplacer: true })
    expect(appels).toEqual([[0, true], [4, false]])
    await expect(envoyerFichier(new Blob(['abc']), 0, async () => { throw new ApiError(409, 'bad_state', 'ce dépôt n’accepte plus de fichier') }, () => {})).rejects.toThrow('n’accepte plus')
    await expect(envoyerFichier(new Blob(['abc']), 0, async () => ({ received: 3 }), () => {}, { arret: () => true })).rejects.toMatchObject({ code: 'cancelled' })
  })

  it('rédige la fiche technique d’un film', () => {
    const fiche: Sheet = {
      service: 'radarr', id: 4, title: 'Le Film', original_title: 'The Movie', artist: null, year: 2024, runtime: 136, genres: ['Action', 'Science-Fiction'],
      ids: { tmdb: 603, imdb: 'tt0133093', tvdb: null, musicbrainz: null },
      files: [{
        name: 'Le.Film.2024.1080p.BluRay.x264-GRP.mkv', group: null, size: 9 * 1024 ** 3, quality: 'Bluray-1080p', release_group: 'GRP', scene_name: 'Le.Film.2024.1080p.BluRay.x264-GRP', edition: null, languages: ['French', 'English'],
        video: { codec: 'x264', resolution: '1920x800', bit_depth: 8, dynamic_range: null, fps: 23.976, bitrate: 9_500_000, scan: 'Progressive' },
        audio: { codec: 'DTS', channels: 5.1, languages: 'fre/eng', bitrate: 1_509_000, streams: 2, sample_rate: null, bits: null },
        subtitles: 'fre/eng', duration: '2:16:17',
      }],
    }
    expect(sheetText(fiche)).toBe([
      'Le Film (2024)',
      'Titre original : The Movie',
      'Durée : 2 h 16 · Genres : Action, Science-Fiction',
      'TMDB : https://www.themoviedb.org/movie/603',
      'IMDb : https://www.imdb.com/title/tt0133093/',
      '',
      'Le.Film.2024.1080p.BluRay.x264-GRP.mkv',
      'Taille : 9 Go · Qualité : Bluray-1080p · Groupe : GRP',
      'Nom de la version : Le.Film.2024.1080p.BluRay.x264-GRP',
      'Vidéo : x264, 1920x800, 8 bits, 23,976 i/s, 9,5 Mb/s, Progressive',
      'Audio : DTS 5.1, français, anglais, 1,5 Mb/s, 2 pistes',
      'Langues : français, anglais',
      'Sous-titres : français, anglais',
      'Durée : 2:16:17',
    ].join('\n'))
    expect(sheetGroups(fiche)).toEqual([])
  })

  it('limite la fiche d’une série à une saison et décrit un album', () => {
    const vide = { size: null, quality: null, release_group: null, scene_name: null, edition: null, languages: [], video: null, audio: null, subtitles: null, duration: null }
    const serie: Sheet = {
      service: 'sonarr', id: 2, title: 'La Série', original_title: null, artist: null, year: 2020, runtime: null, genres: [], ids: { tmdb: 12, imdb: null, tvdb: 77, musicbrainz: null },
      files: [{ ...vide, name: 'S01E01.mkv', group: 'Saison 1' }, { ...vide, name: 'S02E01.mkv', group: 'Saison 2' }],
    }
    expect(sheetGroups(serie)).toEqual(['Saison 1', 'Saison 2'])
    const texte = sheetText(serie, 'Saison 2')
    expect(texte).toContain('https://www.themoviedb.org/tv/12')
    expect(texte).toContain('TVDB : https://thetvdb.com/?tab=series&id=77')
    expect(texte).toContain('Saison 2\n\nS02E01.mkv')
    expect(texte).not.toContain('S01E01')
    const album: Sheet = {
      service: 'lidarr', id: 3, title: 'L’Album', original_title: null, artist: 'Le Groupe', year: 1999, runtime: null, genres: ['Rock'], ids: { tmdb: null, imdb: null, tvdb: null, musicbrainz: 'mbid-1' },
      files: [{ ...vide, name: '01 - Titre.flac', group: null, quality: 'FLAC', audio: { codec: 'FLAC', channels: 2, languages: null, bitrate: 1_011_000, streams: null, sample_rate: 44_100, bits: 16 } }],
    }
    const t = sheetText(album)
    expect(t.split('\n')[0]).toBe('Le Groupe - L’Album (1999)')
    expect(t).toContain('Audio : FLAC stéréo, 1 Mb/s, 44,1 kHz, 16 bits')
    expect(t).toContain('MusicBrainz : https://musicbrainz.org/release-group/mbid-1')
    expect(sheetText({ ...album, files: [] })).toContain('Aucun fichier.')
  })
})
