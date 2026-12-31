import { describe, expect, it } from 'vitest'
import { ago, coverage, cpuLabel, gauges, octets, personName, qualityLabel, transcodeQuality, type ActivitySystem } from './activite'
import { changedChoice, coverageTone, failedSends, freeSpace, initialChoice, introAnalysed, introCoverage, introLabel, introPending, introTone, outroShare, reasonLabel, sourceLabel, type IntroSeason, type IntroSeries, type SendOptions } from './entracte'

describe('réglages d’envoi à Radarr ou Sonarr', () => {
  const options = (defaults: SendOptions['defaults']): SendOptions => ({
    folders: [{ path: '/films', free: 5 * 1024 ** 3 }, { path: '/films-4k', free: null }],
    profiles: [{ id: 1, name: 'Any' }, { id: 6, name: 'HD-1080p' }],
    tags: [{ id: 3, label: 'vf' }],
    defaults,
  })

  it('part des réglages habituels du service', () => {
    expect(initialChoice(options({ folder: '/films-4k', profile: 6, tags: [3], availability: 'released' }))).toEqual({ folder: '/films-4k', profile: 6, tags: [3] })
  })

  it('part des réglages du titre déjà présent, et ne garde que les changements', () => {
    const o = options({ folder: '/films-4k', profile: 6, tags: [3], availability: null })
    const actuel = initialChoice(o, { folder: '/films', profile: 1, tags: [] })!
    expect(actuel).toEqual({ folder: '/films', profile: 1, tags: [] })
    expect(changedChoice(actuel, { ...actuel })).toEqual({})
    expect(changedChoice(actuel, { folder: '/films-4k', profile: 1, tags: [3] })).toEqual({ folder: '/films-4k', tags: [3] })
    expect(changedChoice(null, null)).toEqual({})
  })

  it('se rabat sur les premiers proposés et ignore un tag disparu', () => {
    expect(initialChoice(options({ folder: '/ailleurs', profile: null, tags: [8], availability: null }))).toEqual({ folder: '/films', profile: 1, tags: [] })
  })

  it('ne propose rien sans emplacement ou sans profil', () => {
    expect(initialChoice({ ...options({ folder: null, profile: null, tags: [], availability: null }), folders: [] })).toBeNull()
  })

  it('affiche l’espace libre', () => {
    expect(freeSpace(5 * 1024 ** 3)).toBe('5 Go libres')
    expect(freeSpace(1536 * 1024 ** 3)).toBe('1,5 To libres')
    expect(freeSpace(null)).toBe('')
  })
})

describe('états de la détection des intros', () => {
  const saison = (over: Partial<IntroSeason> = {}): IntroSeason => ({ number: 1, episodes: 13, found: 0, state: 'jamais', error: null, updated_at: null, ...over })
  const uneSerie = (...seasons: IntroSeason[]): IntroSeries => ({ id: 's', title: 'Les Veilleurs', year: 2019, seasons })

  it('nomme chaque état en français', () => {
    expect((['jamais', 'en_file', 'en_cours', 'rien', 'erreur'] as const).map((state) => introLabel(saison({ state }))))
      .toEqual(['Jamais analysée', 'En file', 'Analyse en cours', 'Rien trouvé', 'Erreur'])
    expect(introCoverage(saison({ state: 'trouvee', found: 13, outros: 8 }))).toEqual([{ label: 'Intro', n: 13, tone: 'ok' }, { label: 'Générique', n: 8, tone: 'att' }])
    expect(introCoverage(saison({ state: 'trouvee', found: 12 }))[1]).toEqual({ label: 'Générique', n: 0, tone: 'dgr' })
    expect([coverageTone(0, 0), coverageTone(3, 3), coverageTone(4, 3)]).toEqual(['dgr', 'ok', 'ok'])
    const ep = { id: 'e', number: 1, title: 'x', duration: 2000, intro: null, outro: { debut: 1700, fin: 2000 } }
    expect([outroShare(ep), outroShare({ ...ep, outro: null }), outroShare({ ...ep, duration: null })]).toEqual([85, null, null])
    expect([introTone('trouvee'), introTone('erreur'), introTone('en_file'), introTone('en_cours'), introTone('rien'), introTone('jamais')]).toEqual(['ok', 'dgr', 'info', 'info', '', ''])
  })

  it('sait si une série attend son analyse ou en a déjà une', () => {
    expect(introPending(uneSerie(saison(), saison({ state: 'en_file' })))).toBe(true)
    expect(introPending(uneSerie(saison({ state: 'en_cours' })))).toBe(true)
    expect(introPending(uneSerie(saison({ state: 'trouvee' }), saison({ state: 'rien' })))).toBe(false)
    expect(introAnalysed(uneSerie(saison(), saison()))).toBe(false)
    expect(introAnalysed(uneSerie(saison(), saison({ state: 'erreur' })))).toBe(true)
  })
})

describe('envois et fichiers écartés', () => {
  it('envois en échec : acceptées, non envoyées, avec une erreur', () => {
    const base = { kind: 'movie' as const, tmdb_id: 1, seasons: null, title: 'T', year: null, poster_url: null, reason: null, created_at: '', updated_at: '' }
    const items = [
      { ...base, id: 'a', state: 'acceptee' as const, sent: false, send_error: 'dossier introuvable' },
      { ...base, id: 'b', state: 'acceptee' as const, sent: true, send_error: null },
      { ...base, id: 'c', state: 'en_attente' as const, send_error: 'x' },
    ]
    expect(failedSends(items).map((r) => r.id)).toEqual(['a'])
  })
  it('nom des sources de synchronisation', () => {
    expect(sourceLabel('tmdb')).toBe('TMDB')
    expect(sourceLabel('radarr')).toBe('Radarr')
    expect(sourceLabel('autre')).toBe('autre')
  })
  it('raisons d’un fichier écarté', () => {
    expect(reasonLabel('double_extension')).toBe('Deux extensions à la suite')
    expect(reasonLabel('inconnue')).toBe('inconnue')
    expect(reasonLabel('serie_sans_tmdb')).toBe('Série ignorée : aucun identifiant TMDB dans Sonarr')
  })
})

describe('activité', () => {
  const systeme = (over: Partial<ActivitySystem> = {}): ActivitySystem => ({
    cpu: { percent: 42.4, cores: 8, load: [1.5, 0.75, 0.2] },
    memory: { total: 16 * 1024 ** 3, available: 2 * 1024 ** 3 },
    container: { cpus: 3, memory_limit: null, memory_used: 512 * 1024 ** 2 },
    disks: [{ name: 'medias', total: 1000, used: 950, available: 50 }, { name: 'transcoding', total: null, used: null, available: null }],
    transcoding_dir: 0,
    ...over,
  })

  it('jauges du serveur, avec seuils', () => {
    const [cpu, ram, medias, transcodage] = gauges(systeme())
    expect(cpu).toEqual({ label: 'Processeur', percent: 42, detail: '8 cœurs (limité à 3)', tone: '' })
    expect([ram.percent, ram.tone, ram.detail]).toEqual([88, 'att', '14 Go sur 16 Go · dont 512 Mo pour les films'])
    expect([medias.label, medias.percent, medias.tone]).toEqual(['Disque · Médias', 95, 'dgr'])
    expect([transcodage.label, transcodage.percent, transcodage.detail]).toEqual(['Disque · Conversion', null, 'Illisible'])
    expect(gauges(systeme({ cpu: { percent: null, cores: 1, load: null }, container: { cpus: null, memory_limit: null, memory_used: null } }))[0]).toMatchObject({ percent: null, detail: '1 cœur', tone: '' })
  })

  it('libellés des tâches', () => {
    expect(coverage({ covered: 30, duration: 120 })).toBe(25)
    expect(coverage({ covered: 30, duration: null })).toBeNull()
    expect(coverage({ covered: 200, duration: 120 })).toBe(100)
    expect(transcodeQuality({ height: 720, copy: false })).toBe('720p')
    expect(transcodeQuality({ height: null, copy: true })).toBe('Originale, recopiée')
    expect(qualityLabel('original')).toBe('Originale')
    expect([cpuLabel(null), cpuLabel(187.6)]).toEqual(['—', '188 %'])
    expect([octets(null), octets(0), octets(20 * 1024 ** 2)]).toEqual(['—', '0 o', '20 Mo'])
    expect(personName(null)).toBe('inconnu')
    expect(personName({ sub: 'sub-a', name: '' })).toBe('sub-a')
  })

  it('« il y a » relatif', () => {
    const t = Date.parse('2026-12-06T12:00:00Z')
    expect(ago('2026-12-06T11:59:30Z', t)).toBe('à l’instant')
    expect(ago('2026-12-06T11:55:00Z', t)).toBe('il y a 5 min')
    expect(ago('2026-12-06T10:00:00Z', t)).toBe('il y a 2 h')
    expect(ago('2026-12-06T09:45:00Z', t)).toBe('il y a 2 h 15')
    expect(ago('2026-12-04T12:00:00Z', t)).toBe('il y a 2 jours')
    expect(ago(null, t)).toBe('')
  })
})
