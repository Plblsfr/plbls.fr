import { expect, test, type Page, type Route } from '@playwright/test'

const MOI = { sub: 'kc-moi', name: 'moi', plbls: 'https://plbls.fr', gateway: 'https://api.plbls.fr/security', lock_minutes: 10, version: '0.1.0' }
const json = (route: Route, body: unknown, status = 200) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(body) })

const service = (key: string, name: string, plus: Record<string, unknown> = {}) => ({ key, kind: key, name, role: '', configured: true, reachable: true, version: '1.2.3', error: null, alerts: [], ...plus })

function etatInitial() {
  return {
    services: [
      service('radarr', 'Radarr', { alerts: [{ level: 'warning', source: 'IndexerStatusCheck', message: 'Indexeurs indisponibles : Alpha' }] }),
      service('sonarr', 'Sonarr', { reachable: false, version: null, error: 'injoignable (connexion refusée)' }),
      service('prowlarr', 'Prowlarr'),
      service('qbittorrent', 'qBittorrent', { version: '5.1.0', transfer: { download_speed: 3 * 1024 * 1024, upload_speed: 512 * 1024, connection: 'connected' } }),
    ],
    indexers: [
      { id: 2, name: 'Bêta', enabled: true, protocol: 'torrent', privacy: 'public', failing: false, disabled_until: null, last_failure: null },
      { id: 1, name: 'Alpha', enabled: true, protocol: 'torrent', privacy: 'private', failing: true, disabled_until: '2026-11-17T12:00:00Z', last_failure: '2026-11-17T10:00:00Z' },
    ],
    disks: [{ service: 'radarr', path: '/srv/medias/films', free: 250 * 1024 ** 3, accessible: true }, { service: 'sonarr', path: '/srv/medias/series', free: null, accessible: false }],
    queue: [{ service: 'radarr', id: 7, title: 'Le.Film.du.soir.2021.1080p', level: 'warning', state: 'importBlocked', messages: ['Qualité inférieure au fichier présent'] }],
  }
}

const outil = (kind: string, name: string, role: string, plus: Record<string, unknown> = {}) => ({ id: kind, kind, name, role, address: `http://${kind}.exemple.fr`, enabled: true, has_key: true, user: '', has_password: false, ...plus })
const outilsInitiaux = () => ({
  tools: [outil('prowlarr', 'Prowlarr', 'Sites de recherche'), outil('radarr', 'Radarr', 'Films'), outil('sonarr', 'Sonarr', 'Séries'), outil('lidarr', 'Lidarr', 'Musique', { enabled: false }), outil('qbittorrent', 'qBittorrent', 'Téléchargements et partage'), outil('cross-seed', 'cross-seed', 'Partage sur d’autres trackers')],
  suggestions: [{ kind: 'bazarr', name: 'Bazarr', role: 'Sous-titres', address: null }],
})
const DISQUES = [{ path: '/srv/medias', free: 250 * 1024 ** 3, total: 1024 ** 4, parts: [{ service: 'radarr', size: 500 * 1024 ** 3 }, { service: 'sonarr', size: 200 * 1024 ** 3 }] }]

const H1 = 'a1'.repeat(20)
const H2 = 'b2'.repeat(20)
const H3 = 'c3'.repeat(20)
const torrent = (plus: Record<string, unknown>) => ({ state: 'downloading', progress: 0, size: 0, download_speed: 0, upload_speed: 0, eta: 8640000, ratio: 0, category: '', tags: [] as string[], added_at: 0, seeds: 0, peers: 0, download_limit: 0, upload_limit: 0, title: null, ...plus })

function telechargements() {
  return {
    version: 1,
    error: null,
    categories: ['radarr', 'sonarr'],
    tags: ['vf'],
    transfer: { download_speed: 3 * 1024 * 1024, upload_speed: 512 * 1024, download_limit: 0, upload_limit: 0, alternative: false, free_space: 250 * 1024 ** 3, connection: 'connected', peers: 42, dht_nodes: 300 },
    torrents: [
      torrent({ hash: H1, name: 'Le.Film.du.soir.2021.1080p', progress: 0.42, size: 4 * 1024 ** 3, download_speed: 3 * 1024 * 1024, eta: 780, category: 'radarr', tags: ['vf'], seeds: 12, tracker: 'tracker.exemple.fr', title: { service: 'radarr', title: 'Le Film du soir (2021)', detail: null } }),
      torrent({ hash: H2, name: 'Ancien.Film.1999', state: 'stalledUP', progress: 1, size: 700 * 1024 ** 2, ratio: 2.5, seeding_time: 187_200, uploaded: 1750 * 1024 ** 2, tracker: 'tracker.exemple.fr', ratio_limit: 3, seeding_time_limit: 604_800 }),
      torrent({ hash: H3, name: 'Ancien Film 1999', state: 'stalledUP', progress: 1, size: 700 * 1024 ** 2, ratio: 0.5, seeding_time: 3600, uploaded: 350 * 1024 ** 2, tracker: 'autre.exemple.fr', added_at: 3, tags: ['cross-seed'] }),
    ],
  }
}

async function simuler(page: Page) {
  const etat = etatInitial()
  const appels: string[] = []
  const outils = outilsInitiaux()
  const dl = telechargements()
  const fichiers = [
    { index: 0, name: 'Ancien.Film.1999/film.mkv', size: 690 * 1024 ** 2, progress: 1, priority: 1 },
    { index: 1, name: 'Ancien.Film.1999/sample.mkv', size: 10 * 1024 ** 2, progress: 0, priority: 0 },
  ]
  const attente: Route[] = []
  const publier = () => { dl.version++; for (const r of attente.splice(0)) void json(r, dl) }
  const accueil: Record<string, unknown> = { '/api/moi': MOI, '/api/attente': { total: 0, missing: [], access: [], requests: [], reports: [], monitors: [], alerts: [] } }
  await page.route('**/api/**', (route) => json(route, accueil[new URL(route.request().url()).pathname] ?? []))
  await page.route('**/api/regie/**', (route) => {
    const url = new URL(route.request().url())
    url.pathname = url.pathname.slice('/api/regie'.length)
    const methode = route.request().method()
    if (!['/admin/status', '/admin/downloads', '/admin/disks', '/admin/tools'].includes(url.pathname) && !url.pathname.startsWith('/admin/deposits') && !/tools|cross-seeds/.test(url.pathname)) appels.push(`${methode} ${url.pathname}${url.search}`)
    if (url.pathname === '/admin/status') return json(route, { ...etat, services: etat.services.filter((x) => outils.tools.some((t) => t.id === x.key && t.enabled)) })
    if (url.pathname === '/admin/disks') return json(route, { disks: DISQUES })
    if (url.pathname === '/admin/tools' && methode === 'GET') return json(route, outils)
    if (url.pathname.startsWith('/admin/tools')) {
      const id = url.pathname.split('/')[3]
      if (url.pathname.endsWith('/secret')) return json(route, { key: 'cle-gardee', password: '' })
      if (methode === 'DELETE') { outils.tools = outils.tools.filter((t) => t.id !== id); return route.fulfill({ status: 204 }) }
      const corps = route.request().postDataJSON() as Record<string, unknown>
      appels.push(`${methode} ${url.pathname} ${JSON.stringify(corps)}`)
      if (methode === 'PUT') {
        const t = outils.tools.find((x) => x.id === id)!
        Object.assign(t, corps)
        if (t.enabled && !etat.services.some((x) => x.key === id)) etat.services.push(service(id, t.name))
        return json(route, t)
      }
      if (corps.address === 'http://refuse') return json(route, { error: 'invalid', message: 'L’adresse doit ressembler à http://nom:port.' }, 400)
      const t = outil(`autre-${outils.tools.length}`, String(corps.name), String(corps.role), { kind: 'autre', address: corps.address, has_key: !!corps.key })
      outils.tools.push(t)
      etat.services.push({ ...service(t.id, t.name), version: null as unknown as string })
      return json(route, t, 201)
    }
    if (url.pathname === '/admin/cross-seeds/search') {
      const corps = route.request().postDataJSON() as { hash?: string }
      appels.push(`CROSS ${corps.hash ?? 'tous'}`)
      return corps.hash ? route.fulfill({ status: 204 }) : json(route, { error: 'search_running', message: 'Une recherche est déjà en cours, ou la dernière est trop récente.' }, 409)
    }
    if (url.pathname.startsWith('/admin/deposits') || url.pathname.startsWith('/admin/library')) return depots(route, url, methode)
    if (url.pathname === '/admin/downloads') {
      if (url.searchParams.get('since') === String(dl.version)) { attente.push(route); return }
      return json(route, dl)
    }
    if (methode === 'POST' && url.pathname.startsWith('/admin/downloads/')) {
      const corps = route.request().postDataJSON() as { hashes?: string[]; delete_files?: boolean; ids?: number[]; priority?: number }
      appels[appels.length - 1] += ` ${JSON.stringify(corps)}`
      const cible = dl.torrents.find((t) => corps.hashes?.includes(t.hash))
      if (url.pathname.endsWith('/pause') && cible) cible.state = 'stoppedDL'
      if (url.pathname.endsWith('/resume') && cible) cible.state = 'downloading'
      if (url.pathname.endsWith('/delete')) dl.torrents = dl.torrents.filter((t) => !corps.hashes?.includes(t.hash))
      if (url.pathname.endsWith('/files')) fichiers[1].priority = corps.priority ?? 1
      publier()
      return route.fulfill({ status: 204 })
    }
    if (url.pathname === `/admin/downloads/${H2}`) return json(route, { hash: H2, files: fichiers, title: { service: 'radarr', title: 'Ancien Film (1999)', detail: null } })
    if (methode === 'POST' && url.pathname === '/admin/indexers/1/test') return json(route, { ok: false, message: 'Connexion refusée par le site' })
    if (methode === 'POST' && url.pathname === '/admin/indexers/2/test') return json(route, { ok: true, message: null })
    if (methode === 'DELETE' && url.pathname === '/admin/queue/radarr/7') { etat.queue = []; return route.fulfill({ status: 204 }) }
    return json(route, { error: 'not_found', message: 'introuvable' }, 404)
  })
  const DEPOT = 'c3'.repeat(20)
  const depot = { id: DEPOT, name: 'Film.2024', state: 'upload', created_at: 1_794_000_000, tracker: 'tracker.exemple.fr', private: true, size: 8, received: 0, imported: [] as string[], error: null as string | null,
    files: [{ index: 0, path: 'Film.2024/film.mkv', size: 5, received: 0, valid: null as number | null }, { index: 1, path: 'Film.2024/Subs/fr.srt', size: 3, received: 0, valid: null as number | null }] }
  const etatDepots = { cree: false, verifications: 0, attente: [] as Route[], recus: [] as string[] }
  const finir = (state: string, valides: (number | null)[]) => {
    depot.state = state
    depot.files.forEach((f, i) => (f.valid = valides[i]))
    for (const r of etatDepots.attente.splice(0)) void json(r, depot)
  }
  function depots(route: Route, url: URL, methode: string) {
    const chemin = url.pathname
    if (chemin === '/admin/deposits' && methode === 'GET') return json(route, { items: etatDepots.cree ? [depot] : [], used: etatDepots.cree ? 8 : 0, limit: 200 * 1024 ** 3 })
    if (chemin === '/admin/deposits' && methode === 'POST') { etatDepots.cree = true; return json(route, depot, 201) }
    if (chemin === `/admin/deposits/${DEPOT}` && methode === 'GET') {
      if (url.searchParams.get('wait') === depot.state) { etatDepots.attente.push(route); return }
      return json(route, depot)
    }
    if (chemin === `/admin/deposits/${DEPOT}` && methode === 'DELETE') { etatDepots.cree = false; return route.fulfill({ status: 204 }) }
    const fichier = chemin.match(/\/files\/(\d)$/)
    if (fichier && methode === 'PUT') {
      const f = depot.files[Number(fichier[1])]
      const corps = route.request().postDataBuffer() ?? Buffer.alloc(0)
      etatDepots.recus.push(`${f.path}@${url.searchParams.get('offset')}${url.searchParams.get('reset') ? '!' : ''}=${corps.toString()}`)
      f.received = Number(url.searchParams.get('offset')) + corps.length
      if (url.searchParams.get('reset')) f.valid = null
      depot.received = depot.files.reduce((n, x) => n + x.received, 0)
      return json(route, { received: f.received })
    }
    if (chemin.endsWith('/seed')) { etatDepots.verifications++; depot.state = 'checking'; return json(route, depot) }
    if (chemin.endsWith('/import') && methode === 'GET') {
      return json(route, { service: url.searchParams.get('service'), items: url.searchParams.get('service') === 'radarr'
        ? [{ path: 'Film.2024/film.mkv', size: 5, title: { service: 'radarr', title: 'Le Film (2024)', detail: null }, recognized: true, reasons: [] }, { path: 'Film.2024/Subs/fr.srt', size: 3, title: null, recognized: false, reasons: ['Unknown Movie'] }]
        : [] })
    }
    if (chemin.endsWith('/import') && methode === 'POST') {
      const corps = route.request().postDataJSON() as { service: string; movie_id?: number }
      depot.imported = [corps.service]
      return json(route, { service: corps.service, files: corps.movie_id ? 2 : 1 })
    }
    if (chemin === '/admin/library/radarr') return json(route, { items: [{ id: 5, title: 'Le Film du dimanche', detail: null, year: 1987 }] })
    if (chemin === '/admin/library/radarr/5/sheet') {
      return json(route, { service: 'radarr', id: 5, title: 'Le Film du dimanche', original_title: null, artist: null, year: 1987, runtime: 95, genres: ['Comédie'], ids: { tmdb: 42, imdb: null, tvdb: null, musicbrainz: null },
        files: [{ name: 'Le.Film.du.dimanche.1987.1080p.mkv', group: null, size: 4 * 1024 ** 3, quality: 'Bluray-1080p', release_group: 'GRP', scene_name: null, edition: null, languages: ['French'],
          video: { codec: 'x264', resolution: '1920x1080', bit_depth: 8, dynamic_range: null, fps: 24, bitrate: 6_000_000, scan: null }, audio: { codec: 'AC3', channels: 2, languages: 'fre', bitrate: 192_000, streams: 1, sample_rate: null, bits: null }, subtitles: 'fre', duration: '1:35:00' }] })
    }
    return json(route, { error: 'not_found', message: 'introuvable' }, 404)
  }
  return { appels, etatDepots, finir }
}

test('Outils : à traiter, sites de recherche, place sur les disques', async ({ page }) => {
  const s = await simuler(page)
  await page.goto('/#/medias/outils')
  await expect(page.getByText('5 outils allumés, 4 à traiter')).toBeVisible()

  const traiter = page.locator('section', { has: page.getByRole('heading', { name: 'À traiter' }) })
  await expect(traiter.getByRole('listitem').filter({ hasText: 'Sonarr' }).filter({ hasText: 'Injoignable' })).toHaveCount(1)
  await expect(traiter).toContainText('Sonarr ne répond pas bien : ses téléchargements bloqués sont inconnus.')
  const outils = page.locator('section', { has: page.getByRole('heading', { name: 'Outils' }) })
  await expect(outils.getByRole('button', { name: /^Radarr/ })).toContainText('Marche, 1.2.3')
  await expect(outils.getByRole('button', { name: /^Lidarr/ })).toContainText('Éteint')

  const alpha = traiter.getByRole('listitem').filter({ hasText: 'Alpha' })
  await expect(alpha).toContainText('En panne')
  const sites = page.locator('section', { has: page.getByRole('heading', { name: 'Sites de recherche' }) }).getByRole('listitem')
  await expect(sites.nth(0)).toContainText('Bêta')
  await alpha.getByRole('button', { name: 'Essayer' }).click()
  await expect(page.getByText('« Alpha » : le test a échoué.')).toBeVisible()
  await sites.nth(0).getByRole('button', { name: 'Essayer' }).click()
  await expect(page.getByText('« Bêta » répond.')).toBeVisible()

  const place = page.locator('section', { has: page.getByRole('heading', { name: 'Place sur les disques' }) })
  await expect(place).toContainText('774 Go pris sur 1 To')
  await expect(place).toContainText('250 Go libres')
  await expect(place.getByRole('listitem').filter({ hasText: 'Autre' })).toContainText('74 Go')

  const bloque = traiter.getByRole('listitem').filter({ hasText: 'Qualité inférieure au fichier présent' })
  await bloque.getByRole('button', { name: 'Chercher une autre version' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Chercher une autre version' }).click()
  await expect(bloque).toHaveCount(0)
  await expect(page.getByText('3 à traiter')).toBeVisible()
  expect(s.appels).toEqual(['POST /admin/indexers/1/test', 'POST /admin/indexers/2/test', 'DELETE /admin/queue/radarr/7?retry=true'])
})

test('Outils : rallumer Lidarr, changer une clé, ajouter un outil à la main, le retirer', async ({ page }) => {
  const s = await simuler(page)
  await page.goto('/#/medias/outils')
  const outils = page.locator('section', { has: page.getByRole('heading', { name: 'Outils' }) })
  await outils.locator('label', { hasText: 'Utiliser Lidarr' }).click()
  await expect(page.getByText('Lidarr est rallumé.')).toBeVisible()
  await expect(outils.getByRole('button', { name: /^Lidarr/ })).toContainText('Marche')

  await outils.getByRole('button', { name: /^Radarr/ }).click()
  const radarr = page.getByRole('form', { name: 'Réglages de Radarr' })
  await radarr.getByRole('button', { name: 'Voir la clé' }).click()
  await expect(radarr.getByLabel('Clé d’API')).toHaveValue('cle-gardee')
  await radarr.getByRole('button', { name: 'Cacher la clé' }).click()
  await radarr.getByLabel('Adresse').fill('http://films.exemple.fr')
  await radarr.getByRole('button', { name: 'Enregistrer' }).click()
  await expect(radarr.getByRole('status')).toHaveText('Enregistré, Radarr répond.')

  await outils.getByRole('button', { name: 'Ajouter un outil' }).click()
  await outils.getByRole('button', { name: 'Un autre outil' }).click()
  const ajout = page.getByRole('form', { name: 'Ajouter un outil' })
  await ajout.getByLabel('Nom').fill('Mon outil')
  await ajout.getByLabel('Adresse').fill('http://refuse')
  await ajout.getByRole('button', { name: 'Ajouter' }).click()
  await expect(ajout.getByRole('alert')).toContainText('L’adresse doit ressembler à http://nom:port.')
  await ajout.getByLabel('Adresse').fill('http://mon-outil.exemple.fr')
  await ajout.getByRole('button', { name: 'Ajouter' }).click()
  const fiche = page.getByRole('form', { name: 'Réglages de Mon outil' })
  await expect(fiche).toBeVisible()
  await fiche.getByRole('button', { name: 'Retirer' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Retirer' }).click()
  await expect(outils.getByRole('button', { name: /^Mon outil/ })).toHaveCount(0)
  expect(s.appels).toEqual([
    'PUT /admin/tools/lidarr {"enabled":true}',
    'PUT /admin/tools/radarr {"address":"http://films.exemple.fr"}',
    'POST /admin/tools {"kind":"autre","address":"http://refuse","name":"Mon outil","role":""}',
    'POST /admin/tools {"kind":"autre","address":"http://mon-outil.exemple.fr","name":"Mon outil","role":""}',
  ])
})

test('Cross-seeds : titres réunis, recherche d’un titre, refus de tout chercher', async ({ page }) => {
  const s = await simuler(page)
  await page.goto('/#/medias/cross-seeds')
  await expect(page.getByRole('heading', { name: '1 titre sur 1 partagé sur plusieurs trackers' })).toBeVisible()
  const ligne = page.locator('.rg-titres > li')
  await expect(ligne).toHaveCount(1)
  await expect(ligne).toContainText('700 Mo, 2 trackers')
  await expect(ligne).toContainText('autre.exemple.fr')
  await ligne.getByRole('button', { name: /ailleurs/ }).click()
  await expect(ligne).toContainText('recherche demandée')
  await page.getByRole('button', { name: 'Tout chercher' }).click()
  await expect(page.getByText('Une recherche est déjà en cours, ou la dernière est trop récente.')).toBeVisible()
  await page.getByRole('group', { name: 'Partages' }).getByRole('button', { name: /Un seul tracker/ }).click()
  await expect(page.getByText('Aucun titre ne correspond.')).toBeVisible()
  expect(s.appels).toEqual([`CROSS ${H2}`, 'CROSS tous'])
})

test('Téléchargements : filtres, sélection, détail, priorité d’un fichier, suppression', async ({ page }) => {
  const s = await simuler(page)
  await page.goto('/#/medias/torrents')
  const lignes = page.locator('.rg-item')
  await expect(lignes).toHaveCount(2)
  const film = lignes.filter({ hasText: 'Le Film du soir (2021)' })
  const ancien = lignes.filter({ hasText: 'Ancien.Film.1999' })
  await expect(film).toContainText('42 % · fin vers')
  await expect(ancien).toContainText('En partage')
  await expect(ancien).toContainText('autre.exemple.fr, tracker.exemple.fr')
  const bandeau = page.getByLabel('Session qBittorrent')
  await expect(bandeau).toContainText('774 Go pris')
  await expect(bandeau).toContainText('250 Go libres')

  await page.getByRole('combobox', { name: /^Type/ }).selectOption('film')
  await expect(lignes).toHaveCount(1)
  await page.getByRole('combobox', { name: /^Tracker/ }).selectOption('autre.exemple.fr')
  await expect(page.getByText('Aucun téléchargement ne correspond.')).toBeVisible()
  await page.getByRole('button', { name: 'Effacer les filtres' }).click()
  await expect(lignes).toHaveCount(2)
  await page.getByRole('combobox', { name: /^Objectif/ }).selectOption('encours')
  await expect(lignes).toHaveCount(1)
  await page.getByRole('button', { name: 'Effacer les filtres' }).click()
  await page.getByRole('group', { name: 'État' }).getByRole('button', { name: /En partage/ }).click()
  await expect(lignes).toHaveCount(1)
  await page.getByRole('group', { name: 'État' }).getByRole('button', { name: /Tous/ }).click()

  await film.locator('.rg-ligne').click()
  await expect(film).toContainText('Radarr · Le.Film.du.soir.2021.1080p')
  await film.getByRole('button', { name: 'Suspendre' }).click()
  await expect(film.getByRole('button', { name: 'Reprendre' })).toBeVisible()

  await ancien.locator('.rg-ligne').click()
  await expect(ancien).toContainText('ratio 3 ou 7 j')
  await ancien.getByRole('button', { name: /^tracker\.exemple\.fr/ }).click()
  await page.getByRole('menuitem', { name: 'Fichiers et réglages' }).click()
  const fiche = page.getByRole('dialog')
  await expect(fiche).toContainText('Ancien Film (1999)')
  await fiche.getByLabel('Priorité de Ancien.Film.1999/sample.mkv').selectOption('7')
  await expect(fiche.getByLabel('Priorité de Ancien.Film.1999/sample.mkv')).toHaveValue('7')
  await page.keyboard.press('Escape')

  await page.getByLabel('Choisir Ancien.Film.1999').check()
  const lot = page.getByRole('group', { name: 'Actions sur la sélection' })
  await expect(lot).toContainText('1 choisi, 700 Mo')
  await lot.getByRole('button', { name: 'Supprimer…' }).click()
  await page.getByRole('menuitem', { name: 'Supprimer avec les fichiers' }).click()
  await expect(page.getByRole('alertdialog')).toContainText('partagé sur 2 trackers')
  await page.getByRole('alertdialog').getByRole('button', { name: 'Supprimer avec les fichiers' }).click()
  await expect(lignes).toHaveCount(1)
  expect(s.appels).toEqual([
    `POST /admin/downloads/pause {"hashes":["${H1}"]}`,
    `GET /admin/downloads/${H2}`,
    `POST /admin/downloads/${H2}/files {"ids":[1],"priority":7}`,
    `GET /admin/downloads/${H2}`,
    `POST /admin/downloads/delete {"hashes":["${H2}","${H3}"],"delete_files":true}`,
  ])
})

test('Dépôts : .torrent, fichiers, vérification, remplacement d’un fichier non conforme, import', async ({ page }) => {
  const s = await simuler(page)
  await page.goto('/#/medias/depots')
  await expect(page.getByText('Aucun dépôt pour l’instant.')).toBeVisible()
  await page.getByLabel('Fichier .torrent').setInputFiles({ name: 'film.torrent', mimeType: 'application/x-bittorrent', buffer: Buffer.from('d4:infoe') })
  const carte = page.locator('.rg-depot')
  await expect(carte).toContainText('Film.2024')
  await expect(carte).toContainText('tracker.exemple.fr')
  await expect(carte).toContainText('Fichiers attendus')

  await page.getByLabel('Fichiers du dépôt').setInputFiles([
    { name: 'sous-titres.srt', mimeType: 'text/plain', buffer: Buffer.from('srt') },
    { name: 'film.mkv', mimeType: 'video/x-matroska', buffer: Buffer.from('film.') },
    { name: 'intrus.txt', mimeType: 'text/plain', buffer: Buffer.from('pas attendu') },
  ])
  await expect(carte).toContainText('Prêt à vérifier')
  expect(s.etatDepots.recus).toEqual(['Film.2024/film.mkv@0=film.', 'Film.2024/Subs/fr.srt@0=srt'])

  await carte.getByRole('button', { name: 'Vérifier et partager' }).click()
  await expect(carte).toContainText('qBittorrent vérifie les fichiers')
  await expect.poll(() => s.etatDepots.attente.length).toBe(1)
  s.finir('mismatch', [1, 0.4])
  await expect(carte).toContainText('Fichiers non conformes')
  await expect(carte).toContainText('40 % conforme')
  await expect(carte.getByRole('button', { name: 'Revérifier' })).toBeDisabled()

  const choix = page.waitForEvent('filechooser')
  await carte.getByRole('button', { name: 'Remplacer fr.srt' }).click()
  await (await choix).setFiles({ name: 'bon.srt', mimeType: 'text/plain', buffer: Buffer.from('SRT') })
  await expect(carte.getByRole('button', { name: 'Revérifier' })).toBeEnabled()
  expect(s.etatDepots.recus.at(-1)).toBe('Film.2024/Subs/fr.srt@0!=SRT')
  await carte.getByRole('button', { name: 'Revérifier' }).click()
  await expect.poll(() => s.etatDepots.attente.length).toBe(1)
  s.finir('seeding', [null, null])
  await expect(carte).toContainText('En partage')
  await expect(page.getByText('« Film.2024 » est vérifié et en partage.')).toBeVisible()
  expect(s.etatDepots.verifications).toBe(2)

  await carte.getByRole('button', { name: 'Importer dans la bibliothèque' }).click()
  const fiche = page.getByRole('dialog')
  await expect(fiche).toContainText('→ Le Film (2024)')
  await expect(fiche).toContainText('Ce fichier ne correspond à aucun film connu.')
  await expect(fiche.getByRole('button', { name: 'Importer 1 fichier' })).toBeEnabled()
  await fiche.getByLabel('Chercher un film de la bibliothèque').fill('dimanche')
  await fiche.getByRole('button', { name: 'Le Film du dimanche (1987)' }).click()
  await fiche.getByRole('button', { name: 'Importer 2 fichiers' }).click()
  await expect(page.getByText('2 fichiers confiés à Radarr, qui termine l’import.')).toBeVisible()
  await expect(carte).toContainText('importé dans Radarr')

  await carte.getByRole('button', { name: 'Supprimer' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Supprimer' }).click()
  await expect(page.getByText('Aucun dépôt pour l’instant.')).toBeVisible()
})

test('Fiche technique : recherche d’un film et texte à copier', async ({ page }) => {
  await simuler(page)
  await page.goto('/#/medias/fiche')
  await page.getByLabel('Chercher dans la bibliothèque').fill('dimanche')
  await page.getByRole('button', { name: /Le Film du dimanche \(1987\)/ }).click()
  const fiche = page.getByLabel('Fiche technique')
  await expect(fiche).toContainText('Le Film du dimanche (1987)')
  await expect(fiche).toContainText('Durée : 1 h 35 · Genres : Comédie')
  await expect(fiche).toContainText('TMDB : https://www.themoviedb.org/movie/42')
  await expect(fiche).toContainText('Vidéo : x264, 1920x1080, 8 bits, 24 i/s, 6 Mb/s')
  await expect(fiche).toContainText('Audio : AC3 stéréo, français, 192 kb/s')
  await expect(page.getByRole('button', { name: 'Copier' })).toBeVisible()
  await page.getByRole('button', { name: 'Retour aux résultats' }).click()
  await expect(page.getByRole('button', { name: /Le Film du dimanche/ })).toBeVisible()
})

test('Fiche technique au téléphone : toucher un résultat garde la fiche ouverte', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 664 })
  await simuler(page)
  await page.goto('/#/medias/fiche')
  await page.getByRole('button', { name: 'Ouvrir la recherche' }).click()
  await page.getByLabel('Chercher dans la bibliothèque').fill('dimanche')
  await page.getByRole('button', { name: /Le Film du dimanche \(1987\)/ }).click()
  await page.waitForTimeout(600)
  await expect(page.getByLabel('Fiche technique')).toContainText('Le Film du dimanche (1987)')
})
