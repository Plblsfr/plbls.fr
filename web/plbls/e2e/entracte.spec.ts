import { expect, test, type Page, type Route } from '@playwright/test'
import { ecranPlein } from './plein-ecran'

// Trois profils : Entracte seul, Estompe seul, les deux. Les deux API sont simulées ; on vérifie ce que l'app affiche
// et qu'aucun appel à l'API d'Estompe ne renvoie d'erreur à une personne qui n'a qu'Entracte.

const ESTOMPE = 'http://estompe.test'
const ENTRACTE = 'http://entracte.test'

const film = { id: '11111111-1111-1111-1111-111111111111', kind: 'movie', title: 'Le Film du soir', year: 2021, overview: 'Un film.', duration: 5400, genres: ['Drame'], season: null, episode: null, series_id: null, series_title: null, poster: false, backdrop: false, progress: null, available: true }

const pistes = {
  audio: [{ n: 0, label: 'English (EAC3, 5.1)', language: 'eng' }, { n: 1, label: 'VFQ (AC3, 5.1)', language: 'fre' }, { n: 2, label: 'VFF (AC3, 5.1)', language: 'fre' }],
  subtitles: [{ n: 0, label: 'English', language: 'eng', forced: false }, { n: 1, label: 'Français', language: 'fre', forced: false }, { n: 2, label: 'Français forcés', language: 'fre', forced: true }],
}

type Titre = Omit<typeof film, 'season' | 'episode' | 'series_id' | 'series_title' | 'progress'> & { season: number | null; episode: number | null; series_id: string | null; series_title: string | null; progress: { position: number; duration: number; seen: boolean } | null; seen_at?: string }
type Profil = { estompe: boolean; entracte: boolean; admin?: boolean; telechargement?: boolean; historique?: Titre[]; reprise?: Titre[]; episodes?: Titre[]; catalogue?: Titre[]; refuser?: boolean }

const SERIE = '66666666-6666-6666-6666-666666666666'
const serie = { ...film, id: SERIE, kind: 'series', title: 'Les Veilleurs', overview: 'Dans un port coupé du monde, une équipe de nuit surveille ce que la mer rapporte.', duration: 0 }
const episodeDe = (saison: number, n: number, over: Partial<Titre> = {}): Titre => ({ ...film, id: `77777777-7777-7777-7777-0000000${saison}000${n}`, kind: 'episode', title: `Épisode ${n}`, duration: 3000, season: saison, episode: n, series_id: SERIE, series_title: serie.title, ...over })
const vuPar = (e: Titre, vu: boolean): Titre => ({ ...e, progress: vu ? { position: 0, duration: 3000, seen: true } : null })

const demandeAcceptee = { id: '22222222-2222-2222-2222-222222222222', kind: 'movie', tmdb_id: 501, seasons: null, title: 'Le Règne animal', year: 2023, poster_url: null, state: 'acceptee', reason: null, created_at: '2026-11-18T21:00:00.000Z', updated_at: '2026-11-18T21:00:00.000Z', sent: true, send_error: null, requesters: [{ name: 'camille', joined_at: '2026-11-18T21:00:00.000Z' }] }
const demandeEnCours = { ...demandeAcceptee, id: '33333333-3333-3333-3333-333333333333', tmdb_id: 502, title: 'Dune : Deuxième partie', year: 2024 }
const titresArr = [
  { service: 'radarr', id: 41, tmdb_id: 501, title: 'Le Règne animal', year: 2023, monitored: true, profile: 7, folder: '/films', status: 'released', size: 0, has_file: false, available: true, file: null },
  { service: 'radarr', id: 42, tmdb_id: 502, title: 'Dune : Deuxième partie', year: 2024, monitored: true, profile: 7, folder: '/films', status: 'released', size: 0, has_file: false, available: true, file: null },
  { service: 'sonarr', id: 7, tmdb_id: 601, title: 'Andor', year: 2022, monitored: true, profile: 3, folder: '/series', status: 'ended', size: 152471334912, episodes: 24, episode_files: 20, monitor_new: true, seasons: [{ number: 0, monitored: false, episodes: 2, episode_files: 0, size: 0 }, { number: 1, monitored: true, episodes: 12, episode_files: 8, size: 60000000000 }, { number: 2, monitored: true, episodes: 12, episode_files: 12, size: 92000000000 }] },
]
const fileArr = [
  { service: 'radarr', id: 55, title_id: 42, tmdb_id: 502, title: 'Dune : Deuxième partie', year: 2024, episode: null, release: 'Dune.Part.Two.2024.MULTI.1080p.BluRay.x264-GROUPE', quality: 'Bluray-1080p', indexer: 'Indexeur 1', client: 'qBittorrent', protocol: 'torrent', size: 15246635827, left: 5793721614, progress: 62, state: 'downloading', messages: [], eta: null, importable: true },
  { service: 'sonarr', id: 56, title_id: 7, tmdb_id: 601, title: 'Andor', year: 2022, episode: { id: 704, season: 1, number: 4, title: 'Aldhani' }, release: 'Andor.S01E04.FRENCH.1080p.WEB.H264-GROUPE', quality: 'WEBDL-1080p', indexer: 'Indexeur 3', client: 'qBittorrent', protocol: 'torrent', size: 3543348019, left: 0, progress: 100, state: 'blocked', messages: ['Aucun fichier vidéo reconnu dans le téléchargement'], eta: null, importable: true },
]
const releasesArr = [
  { guid: 'g-1', indexer_id: 2, title: 'Le.Regne.Animal.2023.FRENCH.1080p.BluRay.x264-GROUPE', indexer: 'Indexeur 1', protocol: 'torrent', quality: 'Bluray-1080p', languages: ['French'], formats: [], score: 120, size: 12240656794, seeders: 48, leechers: 3, age: 412, approved: true, rejections: [], full_season: false },
  { guid: 'g-2', indexer_id: 2, title: 'Le.Regne.Animal.2023.FRENCH.2160p.UHD.BluRay.REMUX-GROUPE', indexer: 'Indexeur 3', protocol: 'torrent', quality: 'Remux-2160p', languages: ['French'], formats: ['HDR'], score: 150, size: 62384396698, seeders: 14, leechers: 2, age: 402, approved: false, rejections: ['La qualité Remux-2160p n’est pas dans le profil'], full_season: false },
]
const ficheSerie = { ...titresArr[2], profiles: [{ id: 3, name: 'WEB-1080p' }, { id: 4, name: 'Ultra-HD' }], episode_list: [
  { id: 701, season: 1, number: 1, title: 'Kassa', monitored: true, has_file: true, air_date: '2022-09-21T00:00:00Z', quality: 'WEBDL-1080p', size: 3328599654 },
  { id: 704, season: 1, number: 4, title: 'Aldhani', monitored: true, has_file: false, air_date: '2022-09-28T00:00:00Z', quality: null, size: null },
  { id: 710, season: 1, number: 10, title: 'Une seule issue', monitored: true, has_file: false, air_date: '2022-11-09T00:00:00Z', quality: null, size: null },
] }
const manquantsArr = [
  { service: 'radarr', title_id: 41, tmdb_id: 501, title: 'Le Règne animal', year: 2023, profile: 7, last_search: null },
  { service: 'sonarr', title_id: 7, tmdb_id: 601, title: 'Andor', year: 2022, episode: { id: 710, season: 1, number: 10, title: 'Une seule issue' }, air_date: '2022-11-09T00:00:00Z', last_search: null },
]

function administration(chemin: string, methode: string): unknown {
  if (methode !== 'GET') return {}
  switch (chemin) {
    case '/admin/requests': return { items: [demandeAcceptee, demandeEnCours] }
    case '/admin/status': return { sync: [{ source: 'radarr', succeeded_at: '2026-11-19T14:02:00.000Z', attempted_at: null, error: null }, { source: 'sonarr', succeeded_at: '2026-11-19T14:02:00.000Z', attempted_at: null, error: null }], transcoding: { requested: 'auto', active: 'cpu', message: null, running: 0 }, configured: { radarr: true, sonarr: true, tmdb: true, push: false } }
    case '/admin/arr/titles': return { items: titresArr, errors: [], services: { radarr: true, sonarr: true } }
    case '/admin/arr/queue': return { items: fileArr, errors: [] }
    case '/admin/arr/radarr/releases': return { items: releasesArr }
    case '/admin/arr/missing': return { items: manquantsArr, totals: { radarr: 1, sonarr: 4 }, errors: [] }
    case '/admin/arr/history': return { items: [{ service: 'sonarr', title_id: 7, tmdb_id: 601, title: 'Andor', year: 2022, episode: { id: 704, season: 1, number: 4, title: 'Aldhani' }, event: 'failed', release: 'Andor.S01E04.FRENCH.1080p.WEB.H264-GROUPE', quality: 'WEBDL-1080p', date: '2026-11-19T13:00:00Z', indexer: 'Indexeur 3', reason: 'Aucun fichier vidéo' }], errors: [] }
    case '/admin/arr/blocklist': return { items: [], errors: [] }
    case '/admin/arr/sonarr/titles/7': return ficheSerie
    default: return null
  }
}

const json = (route: Route, body: unknown, status = 200) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(body), headers: { 'access-control-allow-origin': 'http://localhost:4174', 'access-control-allow-credentials': 'true' } })

async function simuler(page: Page, p: Profil) {
  const erreursEstompe: string[] = []
  const appelsEstompe: string[] = []
  const ouvertures: { audio: number }[] = []
  const ecrituresAdmin: string[] = []
  const ecritures: string[] = []
  const lectures: string[] = []
  await page.route(`${ESTOMPE}/**`, (route) => {
    const url = new URL(route.request().url())
    appelsEstompe.push(url.pathname)
    if (route.request().method() === 'OPTIONS') return route.fulfill({ status: 204, headers: { 'access-control-allow-origin': 'http://localhost:4174', 'access-control-allow-credentials': 'true', 'access-control-allow-headers': '*', 'access-control-allow-methods': '*' } })
    switch (url.pathname) {
      case '/me':
        return json(route, p.estompe
          ? { activated: true, allowed: true, admin: false, rights: ['access'], id: 'me', pseudo: 'moi', sub: 'kc-moi', cinema: p.entracte, blocks: ['vocal', 'regarder-ensemble'] }
          : { activated: false, allowed: false, admin: false, rights: [] })
      case '/events': return json(route, { events: [] })
      case '/unread': return json(route, { channels: [], dms: [], counts: {} })
      case '/me/notify-settings': return json(route, { levels: {}, types: { dm: true, mention: true, channel: true, voice: true }, preview: true, sound: true })
      case '/avatars': case '/statuses': return json(route, {})
      case '/ws-ticket': return json(route, { ticket: 't' })
      default:
        if (!p.estompe) erreursEstompe.push(url.pathname)
        return json(route, [])
    }
  })
  await page.route(`${ENTRACTE}/**`, (route) => {
    const url = new URL(route.request().url())
    if (route.request().method() === 'OPTIONS') return route.fulfill({ status: 204, headers: { 'access-control-allow-origin': 'http://localhost:4174', 'access-control-allow-credentials': 'true', 'access-control-allow-headers': '*', 'access-control-allow-methods': '*' } })
    if (p.admin && url.pathname.startsWith('/admin/')) {
      const methode = route.request().method()
      if (methode !== 'GET') ecrituresAdmin.push(`${methode} ${url.pathname}${url.search} ${route.request().postData() ?? ''}`.trim())
      const corps = administration(url.pathname, methode)
      return corps === null ? json(route, { error: 'not_found', message: 'introuvable' }, 404) : json(route, corps)
    }
    const methode = route.request().method()
    const [, , titre, sous, numero] = url.pathname.split('/')
    if (methode === 'GET') lectures.push(url.pathname + url.search)
    else if (/\/(seen|continue|history)$/.test(url.pathname)) {
      ecritures.push(`${methode} ${url.pathname} ${route.request().postData() ?? ''}`.trim())
      if (p.refuser) return json(route, { error: 'internal', message: 'erreur interne' }, 500)
      const corps = route.request().postDataJSON()
      if (url.pathname === '/history') p.historique = p.historique?.filter((i) => !corps.titles.includes(i.id))
      else if (sous === 'continue') p.reprise = p.reprise?.filter((i) => i.id !== titre)
      else p.episodes = p.episodes?.map((e) => (titre === e.id || (titre === SERIE && (sous === 'seen' || Number(numero) === e.season)) ? vuPar(e, corps.seen) : e))
      return route.fulfill({ status: 204, headers: { 'access-control-allow-origin': 'http://localhost:4174', 'access-control-allow-credentials': 'true' } })
    }
    if (p.episodes && titre === SERIE) {
      if (!sous) return json(route, serie)
      if (numero) return json(route, { items: p.episodes.filter((e) => e.season === Number(numero)) })
      return json(route, { items: [...new Set(p.episodes.map((e) => e.season))].map((n) => ({ number: n, title: `Saison ${n}`, episode_count: 3, available_count: 3, available: true, poster: false })) })
    }
    switch (url.pathname) {
      case '/me': return json(route, { sub: 'kc-moi', name: 'moi', email: '', permissions: { access: p.entracte, request: p.entracte, admin: !!p.admin, download: !!p.telechargement }, push: { web: false, fcm: false } })
      case '/library': {
        const q = url.searchParams
        const items = (p.catalogue ?? [film]).filter((t) => !p.catalogue || ((!q.get('kind') || t.kind === q.get('kind')) && (!q.get('genre') || t.genres.includes(q.get('genre')!))))
        return json(route, { items, total: items.length })
      }
      case '/discover': return json(route, { items: decouverte(Number(url.searchParams.get('page'))), more: url.searchParams.get('page') === '1', genres: ['Comédie', 'Horreur', 'Science-Fiction'] })
      case '/requests': return json(route, { ...demandeEnCours, id: 'r501', tmdb_id: 501, title: 'Le Règne animal', state: 'en_attente' }, 201)
      case '/genres': return json(route, { genres: p.catalogue ? [...new Set(p.catalogue.flatMap((t) => t.genres))].sort() : ['Drame'] })
      case '/continue': return json(route, { items: p.reprise ?? [] })
      case '/history': return json(route, { items: p.historique ?? [], total: (p.historique ?? []).length })
      case '/notifications': return json(route, { items: [], last_id: 0 })
      case '/requests/mine': return json(route, { items: [] })
      case `/titles/${film.id}`: return json(route, { ...film, ...pistes })
      case `/titles/${film.id}/playback`:
        ouvertures.push(route.request().postDataJSON())
        return json(route, { stream_id: 's1', mode: 'direct', url: '/stream/s1/direct', duration: film.duration, audio: pistes.audio, subtitles: pistes.subtitles.map((t) => ({ ...t, url: `/stream/s1/sub/${t.n}` })) })
      default: return json(route, { error: 'not_found', message: 'introuvable' }, 404)
    }
  })
  return { erreursEstompe, appelsEstompe, ouvertures, ecrituresAdmin, ecritures, lectures }
}

test('Entracte seul : la section Entracte, sans messagerie', async ({ page }) => {
  const s = await simuler(page, { estompe: false, entracte: true })
  await page.goto('/')
  await expect(page.getByRole('heading', { name: 'Accueil d’Entracte', level: 1 })).toBeVisible()
  await expect(page.locator('.film-card strong', { hasText: 'Le Film du soir' })).toBeVisible()
  await expect(page).toHaveURL(/#\/films/)
  await expect(page.getByRole('navigation', { name: 'Navigation principale' }).getByRole('link', { name: 'Entracte, films et séries' })).toHaveAttribute('aria-current', 'page')
  await expect(page.getByRole('link', { name: 'Mes demandes' })).toBeVisible()
  await expect(page.getByText('Messages privés')).toHaveCount(0)
  expect(s.erreursEstompe).toEqual([])
  expect(s.appelsEstompe.filter((c) => c !== '/me' && c !== '/events')).toEqual([])
})

test('Historique : un jour par section, les épisodes d’une série regroupés', async ({ page }) => {
  const maintenant = Date.now()
  const episode = (n: number, serie: string, titre: string, vu: number) => ({ ...film, id: `44444444-4444-4444-4444-${serie}${String(n).padStart(8, '0')}`, kind: 'episode', title: `Épisode ${n}`, season: 1, episode: n, series_id: `55555555-5555-5555-5555-${serie}00000000`, series_title: titre, progress: { position: 3000, duration: 3000, seen: true }, seen_at: new Date(vu).toISOString() })
  const hier = maintenant - 86_400_000
  await simuler(page, { estompe: false, entracte: true, historique: [
    episode(9, 'aaaa', 'Les Veilleurs', maintenant),
    episode(4, 'bbbb', 'La Combe', maintenant),
    episode(8, 'aaaa', 'Les Veilleurs', maintenant),
    episode(7, 'aaaa', 'Les Veilleurs', maintenant),
    { ...film, progress: { position: 5400, duration: 5400, seen: true }, available: false, seen_at: new Date(hier).toISOString() },
    episode(6, 'aaaa', 'Les Veilleurs', hier),
  ] })
  await page.goto('/#/films/seen')
  await expect(page.getByRole('heading', { name: 'Historique', level: 1 })).toBeVisible()
  await expect(page.getByText('6 titres vus')).toBeVisible()
  const aujourdhui = page.getByRole('region', { name: 'Aujourd’hui' })
  await expect(aujourdhui.locator('.film-vu')).toHaveCount(2)
  await expect(aujourdhui.locator('.film-vu').first()).toContainText('Les Veilleurs')
  await expect(aujourdhui.locator('.film-vu').first()).toContainText('S1 É7 à É9 · 3 épisodes')
  await expect(aujourdhui.locator('.film-vu').nth(1)).toContainText('S1 É4 · Épisode 4')
  const veille = page.getByRole('region', { name: 'Hier' })
  await expect(veille.locator('.film-vu')).toHaveCount(2)
  await expect(veille.locator('.film-vu').first()).toContainText('Film · 2021 · 1 h 30')
  await expect(veille.locator('.film-vu').first()).toContainText('Indisponible')
  await expect(veille.locator('.film-vu').nth(1)).toContainText('S1 É6 · Épisode 6')
  if (process.env.CAPTURE_HISTORIQUE) await page.screenshot({ path: process.env.CAPTURE_HISTORIQUE })
})

const catalogue: Titre[] = [
  { ...film, overview: 'Le gardien d’un cinéma de quartier découvre, la veille de la fermeture, une bobine que personne n’a jamais projetée. En la montant, il reconnaît la salle, les fauteuils, et lui-même au dernier rang.' },
  { ...serie, year: 2023, genres: ['Science-Fiction', 'Drame'], backdrop: true, overview: 'Dans un port coupé du monde, une équipe de nuit surveille ce que la mer rapporte. Quand une balise éteinte depuis trente ans se remet à émettre, chacun entend un message différent.' },
  { ...film, id: '88888888-8888-8888-8888-888888888881', title: 'Orbite basse', genres: ['Science-Fiction', 'Thriller'], year: 2024, backdrop: true, overview: 'Seule à bord d’une station qu’on démonte, une ingénieure comprend que l’équipage de relève n’a jamais quitté la Terre.' },
  { ...film, id: '88888888-8888-8888-8888-888888888882', title: 'La Combe', genres: ['Comédie'], year: 2018, overview: null },
]

const absent = { id: null, kind: 'movie', tmdb_id: 501, title: 'Le Règne animal', year: 2023, overview: 'Dans un monde où certains humains se changent peu à peu en animaux, un père cherche sa femme disparue dans la forêt et découvre que son fils se transforme aussi.', genres: ['Science-Fiction', 'Drame'], present: false, requestable: true, poster_url: null, backdrop_url: '/images/tmdb/fond.jpg', request: null }
const decouverte = (n: number) => n === 1
  ? [{ ...catalogue[2], present: true, tmdb_id: 11, requestable: false }, absent, { ...catalogue[1], present: true, tmdb_id: 12, requestable: true },
    { ...absent, tmdb_id: 502, title: 'Dune : Deuxième partie', year: 2024, request: demandeEnCours }, { ...absent, kind: 'series', tmdb_id: 601, title: 'Andor', year: 2022, overview: null }]
  : [absent, { ...absent, tmdb_id: 503, title: 'La Combe d’en face', genres: ['Comédie'] }]

for (const [nom, options] of [['ordinateur', {}], ['téléphone', { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true }]] as const) {
  test.describe(`Catalogue, ${nom}`, () => {
    test.use(options)
    test('tous les titres, demande d’un absent depuis son résumé, puis les seuls disponibles', async ({ page }) => {
      const s = await simuler(page, { estompe: false, entracte: true, catalogue })
      const cartes = page.locator('.film-card')
      const capturer = async (quoi: string) => { if (process.env.CAPTURES) await page.screenshot({ path: `${process.env.CAPTURES}/catalogue-${quoi}-${nom}.png`, animations: 'disabled' }) }
      await page.goto('/#/films/catalogue')
      await expect(page.getByRole('heading', { name: 'Catalogue', level: 1 })).toBeVisible()
      await expect(cartes).toHaveCount(5)
      await expect(cartes.filter({ hasText: 'Orbite basse' })).toContainText('Disponible')
      await expect(cartes.filter({ hasText: 'Dune' })).toContainText('Demandé')
      await capturer('liste')
      await page.getByRole('button', { name: 'Afficher plus' }).click()
      await expect(cartes).toHaveCount(6)

      await cartes.filter({ hasText: 'Le Règne animal' }).click()
      const apercu = page.getByRole('dialog', { name: 'Le Règne animal' })
      await expect(apercu).toContainText('se changent peu à peu en animaux')
      await expect(apercu.getByText('Pas encore disponible', { exact: true })).toBeVisible()
      await capturer('apercu')
      await apercu.getByRole('button', { name: 'Demander', exact: true }).click()
      await apercu.getByRole('button', { name: 'Envoyer la demande' }).click()
      await expect(apercu.getByText('Demandé par toi · en attente')).toBeVisible()
      await page.goBack()
      await expect(apercu).toHaveCount(0)
      await expect(cartes.filter({ hasText: 'Le Règne animal' })).toContainText('Demandé')

      await page.getByRole('combobox', { name: 'Genre' }).selectOption('Horreur')
      await page.getByRole('button', { name: 'Films', exact: true }).click()
      await page.getByRole('combobox', { name: 'Tri' }).selectOption('rating')
      await expect.poll(() => s.lectures.some((l) => l.startsWith('/discover') && l.includes('kind=movie') && l.includes('genre=Horreur') && l.includes('sort=rating'))).toBe(true)

      await page.getByRole('combobox', { name: 'Disponibilité' }).selectOption('disponibles')
      await page.getByRole('button', { name: 'Effacer les filtres' }).click()
      await expect(cartes).toHaveCount(4)
      await page.getByRole('combobox', { name: 'Genre' }).selectOption('Science-Fiction')
      await expect(cartes).toHaveCount(2)
      await cartes.filter({ hasText: 'Orbite basse' }).click()
      await page.getByRole('dialog').getByRole('link', { name: 'Voir la fiche' }).click()
      await expect(page).toHaveURL(new RegExp(`#/films/item/${catalogue[2].id}`))
      await expect(page.getByRole('dialog')).toHaveCount(0)
      await page.goBack()
      await expect(page).toHaveURL(/voir=disponibles/)
      await expect(cartes).toHaveCount(2)
    })
  })
}

test('Estompe seul : la messagerie, aucune entrée Entracte', async ({ page }) => {
  await simuler(page, { estompe: true, entracte: false })
  await page.goto('/')
  await expect(page.getByRole('navigation', { name: 'Navigation principale' })).toBeVisible()
  await expect(page.getByRole('link', { name: /Entracte/ })).toHaveCount(0)
  await page.goto('/#/films')
  await expect(page.getByRole('heading', { name: /pas encore accès à Entracte/ })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Demander l\'accès' })).toBeVisible()
})

test('Estompe et Entracte : la section Entracte remplace l’onglet films', async ({ page }) => {
  await simuler(page, { estompe: true, entracte: true })
  await page.goto('/')
  const entree = page.getByRole('link', { name: 'Entracte, films et séries' })
  await expect(entree).toBeVisible()
  await entree.click()
  await expect(page.getByRole('heading', { name: 'Accueil d’Entracte', level: 1 })).toBeVisible()
  await expect(page.locator('.film-card strong', { hasText: 'Le Film du soir' })).toBeVisible()
  await expect(page.getByRole('searchbox', { name: 'Rechercher un film ou une série' })).toBeVisible()
})

test('Lecteur : langue, sous-titres et volume retenus, commandes au clavier', async ({ page }) => {
  const s = await simuler(page, { estompe: false, entracte: true })
  await page.goto('/#/films/reglages')
  await page.getByLabel('Langue audio').selectOption('vff')
  await page.getByRole('combobox', { name: /^Sous-titres/ }).selectOption('forced')
  await page.goto(`/#/films/watch/${film.id}`)
  await page.getByRole('button', { name: 'Audio et sous-titres' }).click()
  await expect(page.getByRole('button', { name: 'VFF (AC3, 5.1)' })).toHaveAttribute('aria-pressed', 'true')
  await expect(page.getByRole('button', { name: 'Français forcés' })).toHaveAttribute('aria-pressed', 'true')
  await page.getByRole('button', { name: 'Fermer', exact: true }).click()

  const volume = page.getByRole('slider', { name: 'Volume' })
  await page.locator('.film-player .lecteur-media').click({ position: { x: 5, y: 200 } })
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('ArrowDown')
  await expect(volume).toHaveValue('90')
  await page.keyboard.press('m')
  await expect(page.getByRole('button', { name: 'Rétablir le son' })).toBeVisible()
  await page.keyboard.press('m')
  await expect(volume).toHaveValue('90')

  s.ouvertures.length = 0
  await page.reload()
  await expect(page.getByRole('slider', { name: 'Volume' })).toHaveValue('90')
  await page.getByRole('button', { name: 'Audio et sous-titres' }).click()
  await expect(page.getByRole('button', { name: 'VFF (AC3, 5.1)' })).toHaveAttribute('aria-pressed', 'true')
  await expect(page.getByRole('button', { name: 'Français forcés' })).toHaveAttribute('aria-pressed', 'true')
  expect([...new Set(s.ouvertures.map((o) => o.audio))]).toEqual([2])
  const modes = () => page.evaluate(() => [...document.querySelector('video')!.textTracks].map((t) => t.mode))
  const videoPrete = () => page.evaluate(() => document.querySelector('video')!.dispatchEvent(new Event('canplay')))
  await expect.poll(modes).toEqual(['disabled', 'disabled', 'disabled'])
  await videoPrete()
  await expect.poll(modes).toEqual(['disabled', 'disabled', 'showing'])
  await page.getByRole('button', { name: 'Aucun', exact: true }).click()
  await expect.poll(modes).toEqual(['disabled', 'disabled', 'disabled'])
  await page.reload()
  await page.getByRole('button', { name: 'Audio et sous-titres' }).click()
  await expect(page.getByRole('button', { name: 'Français forcés' })).toHaveAttribute('aria-pressed', 'true')
  await videoPrete()
  await expect.poll(modes).toEqual(['disabled', 'disabled', 'showing'])
})

const refuserLecture = async (page: Page, refus: (n: number) => { status: number; corps: string } | null) => {
  let n = 0
  await page.route(`${ENTRACTE}/titles/${film.id}/playback`, (route) => {
    const r = route.request().method() === 'POST' ? refus(++n) : null
    return r ? route.fulfill({ status: r.status, body: r.corps, headers: { 'access-control-allow-origin': 'http://localhost:4174', 'access-control-allow-credentials': 'true' } }) : route.fallback()
  })
}

test('Lecteur : une ouverture coupée deux fois reprend toute seule', async ({ page }) => {
  const s = await simuler(page, { estompe: false, entracte: true })
  await refuserLecture(page, (n) => (n <= 2 ? { status: 502, corps: '<html>Bad Gateway</html>' } : null))
  await page.goto(`/#/films/watch/${film.id}`)
  await expect(page.getByText('Connexion perdue, nouvelle tentative…')).toBeVisible()
  await expect(page.getByText('Bad Gateway')).toHaveCount(0)
  expect(s.ouvertures).toHaveLength(0)
  await expect(page.getByRole('button', { name: 'Audio et sous-titres' })).toBeVisible()
  await expect(page.getByText('Connexion perdue, nouvelle tentative…')).toHaveCount(0)
})

test('Lecteur : une erreur définitive propose de réessayer ou de revenir à la fiche', async ({ page }) => {
  let ouvertures = 0
  await simuler(page, { estompe: false, entracte: true })
  await refuserLecture(page, (n) => { ouvertures = n; return { status: 404, corps: '{"error":"not_found","message":"introuvable"}' } })
  await page.goto(`/#/films/watch/${film.id}`)
  const alerte = page.getByRole('alert').filter({ hasText: 'Ce titre n’est plus disponible.' })
  await expect(alerte).toBeVisible()
  expect(ouvertures).toBe(1)
  await alerte.getByRole('button', { name: 'Réessayer' }).click()
  await expect.poll(() => ouvertures).toBe(2)
  await alerte.getByRole('link', { name: 'Retour à la fiche' }).click()
  await expect(page).toHaveURL(new RegExp(`#/films/item/${film.id}$`))
})

test.describe('grand écran', () => {
  const ecran = { width: 1600, height: 900 }
  test.use({ viewport: ecran, screen: ecran })

  test('Lecteur seul : le bouton et la touche F mettent le lecteur en plein écran, sa vidéo couvre tout l’écran', async ({ page }) => {
    await simuler(page, { estompe: true, entracte: true })
    await page.goto(`/#/films/watch/${film.id}`)
    const bouton = page.getByRole('button', { name: 'Plein écran' })
    await expect(bouton).toBeVisible()
    const plein = { largeur: ecran.width, hauteur: ecran.height, gauche: 0, haut: 0 }
    const attendu = { element: '.film-player', ecran: { largeur: ecran.width, hauteur: ecran.height }, boite: plein, video: plein, hors: [] }
    const pleinEcran = () => page.evaluate(() => !!document.fullscreenElement)
    await bouton.click()
    await expect.poll(pleinEcran).toBe(true)
    await expect.poll(() => ecranPlein(page, '.film-player')).toMatchObject(attendu)
    await page.getByRole('button', { name: 'Plein écran' }).click()
    await expect.poll(pleinEcran).toBe(false)
    await page.locator('.film-player .lecteur-media').click({ position: { x: 5, y: 200 } })
    await page.keyboard.press('f')
    await expect.poll(pleinEcran).toBe(true)
    await expect.poll(() => ecranPlein(page, '.film-player')).toMatchObject(attendu)
    await page.evaluate(() => document.exitFullscreen())
    await expect.poll(pleinEcran).toBe(false)
  })

  test('Lecteur seul : « Épisode suivant » garde le plein écran, et Retour le quitte sans changer d’épisode', async ({ page }) => {
    const episodes = [episodeDe(1, 1), episodeDe(1, 2)]
    await simuler(page, { estompe: false, entracte: true, episodes })
    for (const e of episodes) {
      await page.route(`${ENTRACTE}/titles/${e.id}`, (route) => (route.request().method() === 'GET' ? json(route, { ...e, ...pistes }) : route.fallback()))
      await page.route(`${ENTRACTE}/titles/${e.id}/playback`, (route) => (route.request().method() === 'POST' ? json(route, { stream_id: e.id, mode: 'direct', url: `/stream/${e.id}/direct`, duration: e.duration, audio: pistes.audio, subtitles: [], outro: { debut: 0, fin: 2900 } }) : route.fallback()))
    }
    await page.route(`${ENTRACTE}/stream/**`, () => {})
    const pleinEcran = () => page.evaluate(() => !!document.fullscreenElement?.matches('.film-player'))
    const suivant = new RegExp(`#/films/watch/${episodes[1].id}$`)
    await page.goto(`/#/films/item/${SERIE}`)
    await page.goto(`/#/films/watch/${episodes[0].id}`)
    await expect(page.getByRole('button', { name: 'Audio et sous-titres' })).toBeVisible()
    await page.getByRole('button', { name: 'Plein écran' }).click()
    await expect.poll(pleinEcran).toBe(true)
    await page.getByRole('button', { name: 'Épisode suivant', exact: true }).click()
    await expect(page).toHaveURL(suivant)
    await expect(page.locator('.film-player-title')).toContainText('Épisode 2')
    await page.waitForTimeout(500)
    expect(await pleinEcran()).toBe(true)
    await page.evaluate(() => history.back())
    await expect.poll(pleinEcran).toBe(false)
    await expect(page).toHaveURL(suivant)
    await page.evaluate(() => history.back())
    await expect(page).toHaveURL(new RegExp(`#/films/watch/${episodes[0].id}$`))
  })

  for (const estompe of [true, false]) test(`Lecteur seul : le menu de gauche laisse sa place au film et revient ensuite (${estompe ? 'avec' : 'sans'} messagerie)`, async ({ page }) => {
    await simuler(page, { estompe, entracte: true })
    await page.goto(`/#/films/watch/${film.id}`)
    const menu = page.locator('.nav-drawer .side')
    await expect(page.locator('.film-player')).toBeVisible()
    await expect(menu).toBeHidden()
    expect((await page.locator('.film-player').boundingBox())!.width).toBe(ecran.width)
    await page.getByRole('link', { name: 'Fermer le lecteur' }).click()
    await expect(menu).toBeVisible()
  })

  test('Lecteur seul : le volume reste à droite, à côté des pistes et du plein écran', async ({ page }) => {
    await simuler(page, { estompe: true, entracte: true })
    await page.goto(`/#/films/watch/${film.id}`)
    const pistes = page.getByRole('button', { name: 'Audio et sous-titres' })
    await expect(pistes).toBeVisible()
    const volume = await page.getByRole('slider', { name: 'Volume' }).boundingBox()
    const bouton = await pistes.boundingBox()
    expect(volume!.x).toBeGreaterThan(ecran.width / 2)
    expect(bouton!.x - (volume!.x + volume!.width)).toBeLessThan(24)
  })
})

test('Administration : suivi des demandes, recherche interactive, file, manquants et fiche d’un titre', async ({ page }) => {
  const s = await simuler(page, { estompe: false, entracte: true, admin: true })
  await page.goto('/#/films/admin')
  const enCours = page.locator('li', { hasText: 'Dune : Deuxième partie (2024)' })
  await expect(enCours.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '62')
  const sansRien = page.locator('li', { hasText: 'Le Règne animal (2023)' })
  await expect(sansRien).toContainText('Aucun téléchargement en cours.')
  await sansRien.getByRole('button', { name: 'Relancer la recherche' }).click()
  await expect.poll(() => s.ecrituresAdmin).toContain('POST /admin/arr/radarr/search {"title":41}')

  await sansRien.getByRole('button', { name: 'Choisir une version…' }).click()
  await expect(page.getByRole('heading', { name: 'Le Règne animal (2023)' })).toBeVisible()
  await expect(page.getByText('Refusée par Radarr.')).toBeVisible()
  await page.getByRole('button', { name: 'Télécharger Le.Regne.Animal.2023.FRENCH.1080p.BluRay.x264-GROUPE' }).click()
  await expect(page.getByText('Envoyée', { exact: true })).toBeVisible()
  expect(s.ecrituresAdmin).toContain('POST /admin/arr/radarr/releases {"guid":"g-1","indexer_id":2}')
  await page.getByRole('button', { name: 'Retour' }).click()

  await page.getByRole('button', { name: /^Téléchargements/ }).click()
  const bloque = page.locator('li', { hasText: 'Andor (2022) · S1 É4' })
  await expect(bloque.getByRole('alert')).toContainText('Aucun fichier vidéo reconnu')
  await bloque.getByRole('button', { name: 'Chercher une autre version' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Chercher une autre version' }).click()
  await expect.poll(() => s.ecrituresAdmin).toContain('DELETE /admin/arr/sonarr/queue/56?blocklist=true&search=true')

  await page.getByRole('button', { name: 'Manquants' }).click()
  await expect(page.getByText('Andor (2022) · Saison 1')).toBeVisible()
  await page.getByRole('button', { name: 'Rechercher S1 É10' }).click()
  await expect.poll(() => s.ecrituresAdmin).toContain('POST /admin/arr/sonarr/search {"episodes":[710]}')

  await page.getByRole('button', { name: 'Gérer Andor (2022)' }).click()
  await expect(page.getByRole('heading', { name: 'Andor (2022)' })).toBeVisible()
  await page.getByRole('button', { name: 'Épisodes' }).first().click()
  await expect(page.getByText('Aldhani')).toBeVisible()
  await page.getByRole('checkbox', { name: 'Surveiller S1 É10' }).press('Space')
  await expect.poll(() => s.ecrituresAdmin).toContain('PUT /admin/arr/sonarr/episodes/monitor {"episodes":[710],"monitored":false}')
  await page.getByRole('button', { name: 'Retour' }).click()

  await page.getByRole('button', { name: 'Catalogue' }).click()
  await expect(page.locator('li', { hasText: 'Andor (2022)' })).toContainText('20 épisodes sur 24 En cours')
})

const TELEPHONE = { width: 390, height: 844 }
const capturer = async (page: Page, nom: string) => {
  if (!process.env.CAPTURES) return
  await page.screenshot({ path: `${process.env.CAPTURES}/${nom}-ordinateur.png`, animations: 'disabled' })
  await page.setViewportSize(TELEPHONE)
  await page.screenshot({ path: `${process.env.CAPTURES}/${nom}-telephone.png`, animations: 'disabled' })
  await page.setViewportSize({ width: 1280, height: 720 })
}

test('Fiche d’une série : le bouton saute les épisodes absents et suit ce qui est marqué vu', async ({ page }) => {
  const s = await simuler(page, { estompe: false, entracte: true, episodes: [
    episodeDe(1, 1, { available: false }), episodeDe(1, 2), episodeDe(1, 3, { progress: { position: 900, duration: 3000, seen: false } }),
    episodeDe(2, 1), episodeDe(2, 2), episodeDe(3, 1, { available: false }), episodeDe(3, 2), episodeDe(3, 3),
  ] })
  await page.goto(`/#/films/item/${SERIE}`)
  const bouton = page.locator('.film-actions a')
  await expect(bouton).toContainText('Reprendre seul · S1 É3')
  await capturer(page, 'fiche-serie')
  await page.getByRole('button', { name: 'Vu : S1 É3, Épisode 3' }).press('Enter')
  await expect(page.getByRole('button', { name: 'Vu : S1 É3, Épisode 3' })).toHaveAttribute('aria-pressed', 'true')
  await expect(bouton).toContainText('Regarder seul · S1 É2')
  await expect.poll(() => s.ecritures).toEqual([`PUT /titles/${episodeDe(1, 3).id}/seen {"seen":true}`])
  await page.getByRole('button', { name: 'Marquer la saison comme vue' }).click()
  await expect(page.getByText('3 vus sur 3')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Marquer la saison comme non vue' })).toBeVisible()
  await page.getByRole('button', { name: 'Saison 2' }).click()
  await page.getByRole('button', { name: 'Marquer la saison comme vue' }).click()
  await expect(bouton).toContainText('Regarder seul · S3 É2')
  expect(s.ecritures.slice(1)).toEqual([1, 2].map((n) => `PUT /titles/${SERIE}/seasons/${n}/seen {"seen":true}`))
  await page.getByRole('button', { name: 'Saison 1' }).click()
  await capturer(page, 'fiche-serie-saison-vue')
  await page.getByRole('button', { name: 'Marquer la série comme vue' }).click()
  await expect(page.getByRole('button', { name: 'Marquer la série comme non vue' })).toBeVisible()
  await expect.poll(() => s.ecritures.at(-1)).toBe(`PUT /titles/${SERIE}/seen {"seen":true}`)
})

test('Fiche d’une série : aucun épisode disponible, aucun bouton de lecture ; un refus du serveur annule la marque', async ({ page }) => {
  await simuler(page, { estompe: false, entracte: true, refuser: true, episodes: [episodeDe(1, 1, { available: false }), episodeDe(1, 2, { available: false })] })
  await page.goto(`/#/films/item/${SERIE}`)
  await expect(page.getByRole('button', { name: 'Marquer la série comme vue' })).toBeVisible()
  await expect(page.locator('.film-actions a')).toHaveCount(0)
  await page.getByRole('button', { name: 'Vu : S1 É1, Épisode 1' }).click()
  await expect(page.getByText('Le titre n’a pas pu être marqué comme vu')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Vu : S1 É1, Épisode 1' })).toHaveAttribute('aria-pressed', 'false')
})

const enCours = { position: 1200, duration: 5400, seen: false }

test('Reprendre : retirer un titre au clavier, et le retrouver si le serveur refuse', async ({ page }) => {
  const profil: Profil = { estompe: false, entracte: true, reprise: [
    { ...film, progress: enCours }, episodeDe(2, 1), { ...film, id: '88888888-8888-8888-8888-888888888888', title: 'La Traversée', progress: enCours },
  ] }
  const s = await simuler(page, profil)
  await page.goto('/#/films')
  await expect(page.getByRole('button', { name: 'Retirer Les Veilleurs de Reprendre' })).toBeVisible()
  await capturer(page, 'reprendre')
  await page.getByRole('button', { name: 'Retirer Les Veilleurs de Reprendre' }).press('Enter')
  await expect(page.locator('.film-reprise')).toHaveCount(1)
  await expect.poll(() => s.ecritures).toEqual([`DELETE /titles/${episodeDe(2, 1).id}/continue`])
  await page.getByRole('button', { name: 'Retirer de Reprendre', exact: true }).click()
  await expect(page.locator('.film-une-grand h3')).toHaveText('La Traversée')
  await page.goto('/#/films/continue')
  await expect(page.locator('.film-card')).toHaveCount(1)
  await capturer(page, 'reprendre-tout')
  profil.refuser = true
  await page.getByRole('button', { name: 'Retirer La Traversée de Reprendre' }).click()
  await expect(page.getByText('« La Traversée » n’a pas pu être retiré de Reprendre')).toBeVisible()
  await expect(page.locator('.film-card')).toHaveCount(1)
})

test('Historique : retirer une ligne retire ses épisodes, après confirmation', async ({ page }) => {
  const vu = { position: 3000, duration: 3000, seen: true }
  const seen_at = new Date().toISOString()
  const s = await simuler(page, { estompe: false, entracte: true, historique: [episodeDe(1, 2, { progress: vu, seen_at }), episodeDe(1, 1, { progress: vu, seen_at }), { ...film, progress: vu, seen_at }] })
  await page.goto('/#/films/seen')
  await expect(page.getByText('3 titres vus')).toBeVisible()
  await capturer(page, 'historique')
  await page.getByRole('button', { name: 'Retirer Les Veilleurs de l’historique' }).click()
  await page.getByRole('button', { name: 'Retirer', exact: true }).click()
  await expect(page.locator('.film-vu')).toHaveCount(1)
  await expect(page.getByText('1 titre vu')).toBeVisible()
  await expect.poll(() => s.ecritures).toEqual([`DELETE /history {"titles":["${episodeDe(1, 2).id}","${episodeDe(1, 1).id}"]}`])
})

test('Rubriques : les compteurs ne sont pas relus à chaque navigation', async ({ page }) => {
  const s = await simuler(page, { estompe: false, entracte: true })
  const compteurs = () => s.lectures.filter((l) => l.startsWith('/library') && l.includes('limit=1&') || l.endsWith('limit=1')).length
  await page.goto('/#/films')
  await expect(page.locator('.film-card strong')).toBeVisible()
  await expect.poll(compteurs).toBe(2)
  for (const [rubrique, titre] of [['movies', 'Films'], ['series', 'Séries'], ['seen', 'Historique'], ['continue', 'Reprendre']]) {
    await page.goto(`/#/films/${rubrique}`)
    await expect(page.getByRole('heading', { name: titre, level: 1 })).toBeVisible()
  }
  expect(compteurs()).toBe(2)
})

test.describe('téléphone', () => {
  test.use({ viewport: TELEPHONE, hasTouch: true, isMobile: true })

  const dansLaVue = (page: Page, selecteur: string) => page.locator(selecteur).evaluate((e) => {
    const r = e.getBoundingClientRect()
    return r.left >= 0 && r.right <= innerWidth
  })

  test('Fiche d’une série : le titre d’un épisode reste lisible à côté de ses deux boutons', async ({ page }) => {
    await simuler(page, { estompe: false, entracte: true, telechargement: true, episodes: [episodeDe(1, 1, { title: 'La nuit des longues marées', poster: true }), episodeDe(1, 2)] })
    await page.goto(`/#/films/item/${SERIE}`)
    const titre = page.locator('.film-episode-body').first()
    await expect(titre).toBeVisible()
    expect((await titre.boundingBox())!.width).toBeGreaterThan(80)
    await page.getByRole('button', { name: 'Actions de S1 É1, La nuit des longues marées' }).tap()
    await page.getByRole('menuitem', { name: 'Marquer comme vu' }).tap()
    await expect(page.getByText('1 vu sur 2')).toBeVisible()
    if (process.env.CAPTURES) await page.screenshot({ path: `${process.env.CAPTURES}/fiche-serie-telechargement-telephone.png`, animations: 'disabled' })
  })

  test('Administration : l’onglet actif est amené dans la vue', async ({ page }) => {
    await simuler(page, { estompe: false, entracte: true, admin: true })
    await page.goto('/#/films/admin/catalogue')
    await expect(page.getByRole('heading', { name: 'Administration d’Entracte', level: 1 })).toBeVisible()
    await expect(page.locator('.adm-onglets [aria-pressed="true"]')).toHaveText('Catalogue')
    await expect.poll(() => dansLaVue(page, '.adm-onglets [aria-pressed="true"]')).toBe(true)
    expect(await page.locator('.film-page').evaluate((e) => e.scrollLeft)).toBe(0)
    expect((await page.locator('.adm-onglets').boundingBox())!.height).toBeGreaterThan(40)
    if (process.env.CAPTURES) await page.screenshot({ path: `${process.env.CAPTURES}/administration-telephone.png`, animations: 'disabled' })
  })
})
