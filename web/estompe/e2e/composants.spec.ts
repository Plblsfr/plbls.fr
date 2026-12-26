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

test('À 1024 px : la page tient dans son volet, un guillemet ne quitte jamais son mot', async ({ page }) => {
  await simuler(page, true)
  await page.setViewportSize({ width: 1024, height: 700 })
  await page.goto('/#/admin/composants')
  await expect(page.getByRole('heading', { level: 2, name: 'Segments' })).toBeVisible()
  const volet = page.locator('.adm-page')
  expect(await volet.evaluate((e) => e.scrollWidth - e.clientWidth)).toBe(0)
  expect(await volet.evaluate((e) => e.textContent?.match(/.{0,20}(« | »).{0,20}/)?.[0])).toBeUndefined()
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
  const espaces = page.getByRole('navigation', { name: 'Services', exact: true })
  const premier = espaces.getByRole('link').first()
  const dernier = espaces.getByRole('link').last()
  const suivants = page.getByRole('button', { name: 'Services suivants' })
  const precedents = page.getByRole('button', { name: 'Services précédents' })
  await expect(dernier).toBeInViewport({ ratio: 0.99 })
  await expect(suivants).toHaveCount(0)
  await expect(precedents).toHaveCount(0)

  await page.setViewportSize({ width: 910, height: 700 })
  await expect(suivants).toBeVisible()
  await expect(dernier).not.toBeInViewport({ ratio: 0.99 })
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
  await page.setViewportSize({ width: 905, height: 700 })
  await expect(dernier).toBeInViewport({ ratio: 0.99 })
})

test('Salons vidéos et musique : ouvrir la discussion ou « Marquer comme lu » efface la pastille, regarder les vidéos la garde', async ({ page }) => {
  const lus: string[] = []
  await simuler(page, true)
  await page.route(`${ESTOMPE}/**`, (route) => {
    const { pathname } = new URL(route.request().url())
    if (route.request().method() === 'OPTIONS') return preflight(route)
    if (pathname.endsWith('/read')) { lus.push(pathname); return route.fulfill({ status: 204, headers: cors }) }
    if (pathname === '/servers') return json(route, [{ id: 's1', name: 'Amis', owner_id: 'u2', icon_version: 0 }])
    if (pathname === '/servers/s1') return json(route, {
      server: { id: 's1', name: 'Amis', owner_id: 'u2', icon_version: 0 }, roles: [], permissions: ['view_channel', 'send_messages'],
      channels: [{ id: 'c1', name: 'général', kind: 'text', position: 0 }, { id: 'v1', name: 'clips', kind: 'videos', position: 1 }, { id: 'm1', name: 'sons', kind: 'music', position: 2 }],
      members: [{ id: 'me', pseudo: 'moi', online: true }, { id: 'u2', pseudo: 'camille', online: true }],
    })
    if (pathname === '/unread') return json(route, { channels: ['v1', 'm1'], dms: [], counts: { v1: 2, m1: 3 }, last_read: { v1: '0', m1: '0' } })
    if (/^\/channels\/\w+\/messages$/.test(pathname)) return json(route, { messages: [{ id: '42', channel_id: pathname.split('/')[2], author: { id: 'u2', pseudo: 'camille' }, content: 'https://youtu.be/x', created_at: '2026-01-01T08:00:00Z', edited_at: null, attachments: [], reactions: [], mentions: [] }], has_more: false })
    if (/^\/channels\/\w+\/videos$/.test(pathname)) return json(route, { posts: [], lists: [], sessions: [] })
    return route.fallback()
  })
  await page.goto('/#/s/s1/c1')
  const clips = page.getByRole('link', { name: /clips/ })
  const sons = page.getByRole('link', { name: /sons/ })
  await expect(clips.getByLabel('2 nouveaux messages')).toBeVisible()
  await expect(sons.getByLabel('3 nouveaux messages')).toBeVisible()

  await clips.click()
  const discussion = page.getByRole('tab', { name: 'Discussion' })
  await expect(discussion).toContainText('2')
  expect(lus).toEqual([])
  await discussion.click()
  await expect(clips.getByLabel(/nouveaux messages/)).toHaveCount(0)
  await expect.poll(() => lus).toContain('/channels/v1/read')
  await expect(page.getByText('https://youtu.be/x')).toBeVisible()

  await sons.click({ button: 'right' })
  await page.getByRole('menuitem', { name: 'Marquer comme lu' }).click()
  await expect(sons.getByLabel(/nouveaux messages/)).toHaveCount(0)
  await expect.poll(() => lus).toContain('/channels/m1/read')
  await sons.click({ button: 'right' })
  await expect(page.getByRole('menuitem', { name: 'Copier le nom du salon' })).toBeVisible()
  await expect(page.getByRole('menuitem', { name: 'Marquer comme lu' })).toHaveCount(0)
})
