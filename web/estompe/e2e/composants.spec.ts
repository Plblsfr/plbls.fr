import { expect, test, type Page, type Route } from '@playwright/test'

const ORIGINE = 'http://localhost:4180'
const ESTOMPE = 'http://estompe.test'

const cors = { 'access-control-allow-origin': ORIGINE, 'access-control-allow-credentials': 'true' }
const json = (route: Route, body: unknown) => route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(body), headers: cors })
const preflight = (route: Route) => route.fulfill({ status: 204, headers: { ...cors, 'access-control-allow-headers': '*', 'access-control-allow-methods': '*' } })

async function simuler(page: Page, composants: boolean) {
  const capabilities = { 'estompe:admin.users': { allow: ['*'], deny: [] }, 'estompe:admin.components': { allow: composants ? ['*'] : [], deny: [] } }
  await page.route(`${ESTOMPE}/**`, (route) => {
    const url = new URL(route.request().url())
    if (route.request().method() === 'OPTIONS') return preflight(route)
    switch (url.pathname) {
      case '/me': return json(route, { activated: true, allowed: true, admin: true, rights: ['access', 'admin'], capabilities, id: 'me', pseudo: 'moi', sub: 'kc-moi', blocks: [] })
      case '/unread': return json(route, { channels: [], dms: [], counts: {} })
      case '/me/notify-settings': return json(route, { levels: {}, types: { dm: true, mention: true, channel: true, voice: true }, preview: true, sound: true })
      case '/avatars': case '/statuses': return json(route, {})
      case '/ws-ticket': return json(route, { ticket: 't' })
      default: return json(route, [])
    }
  })
}

test('Sans estompe:admin.components : pas de section Composants, l’adresse ramène à la première section', async ({ page }) => {
  await simuler(page, false)
  await page.goto('/#/admin/composants')
  await expect(page.getByRole('heading', { level: 1, name: /Utilisateurs/ })).toBeVisible()
  await expect(page.getByRole('link', { name: /^composants$/i })).toHaveCount(0)
  await expect(page.locator('#vitrine-Bouton')).toHaveCount(0)
})

test('Avec estompe:admin.components : catalogue vivant, sommaire sans changer de route, thème rendu en sortant', async ({ page }) => {
  await simuler(page, true)
  await page.goto('/#/admin/composants')
  await expect(page.getByRole('heading', { level: 1, name: /Composants/ })).toBeVisible()
  await expect(page.getByRole('link', { name: /^composants$/i }).first()).toBeVisible()
  await expect(page.getByRole('heading', { level: 2, name: 'Segments' })).toBeVisible()
  if (process.env.CAPTURE) await page.screenshot({ path: process.env.CAPTURE })
  const theme = await page.evaluate(() => document.documentElement.dataset.theme)
  await page.getByRole('navigation', { name: 'Composants' }).getByRole('link', { name: 'Alerte' }).click()
  await expect(page).toHaveURL(/#\/admin\/composants$/)
  await expect(page.getByText('Impossible de charger l’historique.').first()).toBeInViewport()
  await page.getByRole('group', { name: 'Thème' }).getByRole('button', { name: 'Fusain' }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await page.goto('/#/admin/users')
  await expect(page.locator('#vitrine-Bouton')).toHaveCount(0)
  expect(await page.evaluate(() => document.documentElement.dataset.theme)).toBe(theme)
})

test('Navigation Espaces : en fenêtre étroite, molette et flèches donnent accès à tous les onglets', async ({ page }) => {
  await simuler(page, true)
  await page.route(/^http:\/\/(tirelire|griffon|escale|regie)\.test\//, (route) => {
    if (route.request().method() === 'OPTIONS') return preflight(route)
    return json(route, new URL(route.request().url()).pathname === '/me' ? { sub: 'kc-moi', name: 'moi', email: '', permissions: { access: true, admin: true } } : [])
  })
  await page.addInitScript(() => localStorage.setItem('estompe.prefs', JSON.stringify({ navigation: 'espaces' })))
  await page.setViewportSize({ width: 1600, height: 700 })
  await page.goto('/')
  const espaces = page.getByRole('navigation', { name: 'Espaces' })
  const premier = espaces.getByRole('link').first()
  const dernier = espaces.getByRole('link').last()
  const suivants = page.getByRole('button', { name: 'Espaces suivants' })
  const precedents = page.getByRole('button', { name: 'Espaces précédents' })
  await expect(dernier).toBeInViewport({ ratio: 0.99 })
  await expect(suivants).toHaveCount(0)
  await expect(precedents).toHaveCount(0)

  await page.setViewportSize({ width: 480, height: 700 })
  await expect(suivants).toBeVisible()
  await expect(dernier).not.toBeInViewport()
  if (process.env.CAPTURE_ESPACES) await page.locator('.espaces-barre').screenshot({ path: `${process.env.CAPTURE_ESPACES}-debut.png` })
  await espaces.hover()
  await page.mouse.wheel(0, 200)
  await expect(precedents).toBeVisible()
  if (process.env.CAPTURE_ESPACES) await page.locator('.espaces-barre').screenshot({ path: `${process.env.CAPTURE_ESPACES}-milieu.png` })
  await page.mouse.wheel(0, 3000)
  await expect(dernier).toBeInViewport({ ratio: 0.99 })
  await expect(suivants).toHaveCount(0)
  await expect(async () => {
    if (await precedents.count()) await precedents.click()
    await expect(premier).toBeInViewport({ ratio: 0.99, timeout: 300 })
  }).toPass()
  await expect(async () => {
    if (await suivants.count()) await suivants.click()
    await expect(dernier).toBeInViewport({ ratio: 0.99, timeout: 300 })
  }).toPass()
  await dernier.click()
  await expect(dernier).toHaveAttribute('aria-current', 'page')
  await page.setViewportSize({ width: 420, height: 700 })
  await expect(dernier).toBeInViewport({ ratio: 0.99 })
})
