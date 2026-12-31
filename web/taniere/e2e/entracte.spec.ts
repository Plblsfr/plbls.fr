import { expect, test, type Page } from '@playwright/test'

const MOI = { sub: 'kc-moi', name: 'moi', plbls: 'https://exemple.fr', gateway: 'https://api.exemple.fr/security', lock_minutes: 10, version: '0.1.0' }
const RACINE = '/api/entracte/admin'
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
    case '/requests': return { items: [demandeAcceptee, demandeEnCours] }
    case '/status': return { sync: [{ source: 'radarr', succeeded_at: '2026-11-19T14:02:00.000Z', attempted_at: null, error: null }, { source: 'sonarr', succeeded_at: '2026-11-19T14:02:00.000Z', attempted_at: null, error: null }], transcoding: { requested: 'auto', active: 'cpu', message: null, running: 0 }, configured: { radarr: true, sonarr: true, tmdb: true, push: false } }
    case '/arr/titles': return { items: titresArr, errors: [], services: { radarr: true, sonarr: true } }
    case '/arr/queue': return { items: fileArr, errors: [] }
    case '/arr/radarr/releases': return { items: releasesArr }
    case '/arr/missing': return { items: manquantsArr, totals: { radarr: 1, sonarr: 4 }, errors: [] }
    case '/arr/history': return { items: [{ service: 'sonarr', title_id: 7, tmdb_id: 601, title: 'Andor', year: 2022, episode: { id: 704, season: 1, number: 4, title: 'Aldhani' }, event: 'failed', release: 'Andor.S01E04.FRENCH.1080p.WEB.H264-GROUPE', quality: 'WEBDL-1080p', date: '2026-11-19T13:00:00Z', indexer: 'Indexeur 3', reason: 'Aucun fichier vidéo' }], errors: [] }
    case '/arr/blocklist': return { items: [], errors: [] }
    case '/arr/sonarr/titles/7': return ficheSerie
    default: return null
  }
}

async function simuler(page: Page) {
  const ecritures: string[] = []
  await page.route('**/api/**', (r) => {
    const url = new URL(r.request().url())
    const methode = r.request().method()
    if (url.pathname === '/api/moi') return r.fulfill({ json: MOI })
    if (url.pathname === '/api/attente') return r.fulfill({ json: { total: 1, missing: [], access: [], requests: [demandeEnCours], reports: [], monitors: [], alerts: [] } })
    if (!url.pathname.startsWith(RACINE)) return r.fulfill({ json: [] })
    const chemin = url.pathname.slice(RACINE.length)
    if (methode !== 'GET') ecritures.push(`${methode} ${chemin}${url.search} ${r.request().postData() ?? ''}`.trim())
    const corps = administration(chemin, methode)
    return corps === null ? r.fulfill({ status: 404, json: { error: 'not_found', message: 'introuvable' } }) : r.fulfill({ json: corps })
  })
  return ecritures
}

test('Administration : suivi des demandes, recherche interactive, file, manquants et fiche d’un titre', async ({ page }) => {
  const ecritures = await simuler(page)
  await page.goto('/#/medias')
  const enCours = page.locator('li', { hasText: 'Dune : Deuxième partie (2024)' })
  await expect(enCours.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '62')
  const sansRien = page.locator('li', { hasText: 'Le Règne animal (2023)' })
  await expect(sansRien).toContainText('Aucun téléchargement en cours.')
  await sansRien.getByRole('button', { name: 'Relancer la recherche' }).click()
  await expect.poll(() => ecritures).toContain('POST /arr/radarr/search {"title":41}')

  await sansRien.getByRole('button', { name: 'Choisir une version…' }).click()
  await expect(page.getByRole('heading', { name: 'Le Règne animal (2023)' })).toBeVisible()
  await expect(page.getByText('Refusée par Radarr.')).toBeVisible()
  await page.getByRole('button', { name: 'Télécharger Le.Regne.Animal.2023.FRENCH.1080p.BluRay.x264-GROUPE' }).click()
  await expect(page.getByText('Envoyée', { exact: true })).toBeVisible()
  expect(ecritures).toContain('POST /arr/radarr/releases {"guid":"g-1","indexer_id":2}')
  await page.getByRole('button', { name: 'Retour' }).click()

  await page.getByRole('navigation', { name: 'Médias', exact: true }).getByRole('link', { name: /^Téléchargements/ }).click()
  const bloque = page.locator('li', { hasText: 'Andor (2022) · S1 É4' })
  await expect(bloque.getByRole('alert')).toContainText('Aucun fichier vidéo reconnu')
  await bloque.getByRole('button', { name: 'Chercher une autre version' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Chercher une autre version' }).click()
  await expect.poll(() => ecritures).toContain('DELETE /arr/sonarr/queue/56?blocklist=true&search=true')

  await page.getByRole('navigation', { name: 'Médias', exact: true }).getByRole('link', { name: 'Catalogue' }).click()
  await page.getByRole('navigation', { name: 'Catalogue' }).getByRole('link', { name: 'Manquants' }).click()
  await expect(page.getByText('Andor (2022) · Saison 1')).toBeVisible()
  await page.getByRole('button', { name: 'Rechercher S1 É10' }).click()
  await expect.poll(() => ecritures).toContain('POST /arr/sonarr/search {"episodes":[710]}')

  await page.getByRole('button', { name: 'Gérer Andor (2022)' }).click()
  await expect(page.getByRole('heading', { name: 'Andor (2022)' })).toBeVisible()
  await page.getByRole('button', { name: 'Épisodes' }).first().click()
  await expect(page.getByText('Aldhani')).toBeVisible()
  await page.getByRole('checkbox', { name: 'Surveiller S1 É10' }).press('Space')
  await expect.poll(() => ecritures).toContain('PUT /arr/sonarr/episodes/monitor {"episodes":[710],"monitored":false}')
  await page.getByRole('button', { name: 'Retour' }).click()

  await page.getByRole('navigation', { name: 'Médias', exact: true }).getByRole('link', { name: 'Catalogue' }).click()
  await expect(page.locator('li', { hasText: 'Andor (2022)' })).toContainText('20 épisodes sur 24 En cours')
})

test('Téléphone : l’onglet ouvert est amené dans la vue', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await simuler(page)
  await page.goto('/#/medias/activite')
  const actif = page.locator('.ad-onglets [aria-current="page"]')
  await expect(actif).toHaveText('Serveur')
  await expect(actif).toBeInViewport({ ratio: 1 })
})
