import { expect, test, type Page } from '@playwright/test'
import { PELLICULE, serveurPellicule, simulerPellicule } from './faux-pellicule'

const cors = { 'access-control-allow-origin': 'http://localhost:4179', 'access-control-allow-credentials': 'true' }
const sansSession = (page: Page) => page.route(`${PELLICULE}/me`, (r) => r.fulfill({ status: 401, json: { error: 'unauthorized' }, headers: cors }))
const deborde = (page: Page) => page.evaluate(() => document.documentElement.scrollWidth > innerWidth)

test('Pellicule seule : photos, onglets, thème et aucun appel à un autre service', async ({ page }) => {
  await simulerPellicule(page)
  const autres = new Set<string>()
  page.on('request', (r) => { const h = new URL(r.url()).host; if (!['localhost:4179', 'pellicule.test'].includes(h) && !/^(data|blob):/.test(r.url())) autres.add(h) })
  await page.goto('/pellicule/')
  await expect(page).toHaveURL(/#\/pellicule$/)
  await expect(page).toHaveTitle('Photos · Pellicule')
  await expect(page.getByRole('button', { name: 'Photo IMG_1001.jpg' })).toBeVisible()
  await expect(page.getByRole('link', { name: 'Accueil' })).toHaveCount(0)
  await page.getByRole('navigation', { name: 'Pellicule' }).getByRole('link', { name: 'Albums' }).click()
  await expect(page).toHaveTitle('Albums · Pellicule')
  await page.getByRole('button', { name: /Camille/ }).click()
  await page.getByText('Thème sombre').click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await expect.poll(() => page.evaluate(() => history.state.etape.couche)).toBe(0)
  await page.reload()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  expect([...autres]).toEqual([])
})

test('sans session : connexion avec retour ici ; session perdue en route', async ({ page }) => {
  await simulerPellicule(page)
  await sansSession(page)
  await page.goto('/pellicule/#/pellicule/albums')
  const lien = page.getByRole('link', { name: 'Se connecter' })
  await expect(lien).toHaveAttribute('href', `http://gateway.test/auth/login?redirect=${encodeURIComponent('http://localhost:4179/pellicule/#/pellicule/albums')}`)
  await expect(page.getByText('Ta session a expiré')).toHaveCount(0)
  await page.unroute(`${PELLICULE}/me`)
  await page.reload()
  await expect(page.getByRole('heading', { name: 'Albums' }).first()).toBeVisible()
  await page.route(`${PELLICULE}/**`, (r) => r.fulfill({ status: 401, json: { error: 'unauthorized' }, headers: cors }))
  await page.getByRole('link', { name: 'Favoris' }).click()
  await expect(page.getByText('Ta session a expiré')).toBeVisible()
})

test('sans accès : renvoi vers Plbls pour le demander', async ({ page }) => {
  const srv = serveurPellicule()
  srv.acces = false
  await simulerPellicule(page, srv)
  await page.goto('/pellicule/')
  await expect(page.getByRole('heading', { name: /pas encore accès à Pellicule/ })).toBeVisible()
  await expect(page.getByRole('link', { name: 'Demander l\'accès dans Plbls' })).toHaveAttribute('href', 'http://localhost:4179/#/pellicule')
  await expect(page.getByRole('link', { name: 'Conditions' })).toHaveAttribute('href', 'http://localhost:4179/cgu.html')
  srv.acces = true
  await page.getByRole('button', { name: 'J\'ai reçu l\'accès' }).click()
  await expect(page.getByRole('button', { name: 'Photo IMG_1001.jpg' })).toBeVisible()
})

test('service en panne : l’écran d’attente le dit', async ({ page }) => {
  await simulerPellicule(page)
  await page.route(`${PELLICULE}/me`, (r) => r.abort())
  await page.goto('/pellicule/')
  await expect(page.getByText('Pellicule ne répond pas').first()).toBeVisible()
})

test('installable : manifeste, icônes et service worker', async ({ page, request }) => {
  await simulerPellicule(page)
  await page.goto('/pellicule/')
  const manifeste = await (await request.get((await page.locator('link[rel="manifest"]').getAttribute('href'))!)).json()
  expect(manifeste).toMatchObject({ name: 'Pellicule', id: '/pellicule/', start_url: '/pellicule/', scope: '/pellicule/', display: 'standalone' })
  for (const i of manifeste.icons) expect((await request.get(`/pellicule/${i.src}`)).headers()['content-type']).toContain('svg')
  expect((await request.get('/pellicule/sw.js')).ok()).toBe(true)
  await expect(page.getByRole('button', { name: /Camille/ })).toBeVisible()
  await page.evaluate(() => { const e = Object.assign(new Event('beforeinstallprompt', { cancelable: true }), { prompt: async () => { document.title = 'proposé' } }); dispatchEvent(e) })
  await page.getByRole('button', { name: /Camille/ }).click()
  await page.getByText('Installer Pellicule').click()
  await expect(page).toHaveTitle('proposé')
})

test('au téléphone : le menu s’ouvre, se ferme après un choix et rien ne déborde', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await simulerPellicule(page)
  await page.goto('/pellicule/')
  await expect(page.getByRole('button', { name: 'Photo IMG_1001.jpg' })).toBeVisible()
  expect(await deborde(page)).toBe(false)
  await page.getByRole('button', { name: /menu/i }).first().click()
  await expect(page.locator('.app')).toHaveAttribute('data-nav', 'open')
  await page.getByRole('link', { name: 'Corbeille' }).click()
  await expect(page.locator('.app')).toHaveAttribute('data-nav', 'closed')
})

for (const [largeur, hauteur] of [[1280, 800], [390, 844]]) for (const [choix, arrivee] of [['Ouvrir Plbls', 'http://localhost:4179/'], ['Se déconnecter', `http://gateway.test/auth/logout?redirect=${encodeURIComponent('http://localhost:4179/pellicule/')}`]]) {
  test(`« ${choix} » quitte bien l’application (${largeur} px)`, async ({ page }) => {
    await page.setViewportSize({ width: largeur, height: hauteur })
    await simulerPellicule(page)
    await page.route((u) => u.href === arrivee, (r) => r.fulfill({ contentType: 'text/html', body: '<h1>Ailleurs</h1>' }))
    await page.goto('/pellicule/')
    await expect(page.getByRole('button', { name: 'Photo IMG_1001.jpg' })).toBeVisible()
    if (largeur < 900) await page.getByRole('button', { name: /menu/i }).first().click()
    await page.getByRole('button', { name: /Camille/ }).click()
    await page.getByText(choix).click()
    await expect(page.getByRole('heading', { name: 'Ailleurs' })).toBeVisible()
    expect(page.url()).toBe(arrivee)
  })
}
