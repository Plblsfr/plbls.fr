import AxeBuilder from '@axe-core/playwright'
import { expect, type Page, type Route, test } from '@playwright/test'

const AT = '2026-12-28T19:00:00Z'
const MOI = { sub: 'kc-camille', name: 'Camille', plbls: 'https://plbls.fr', gateway: 'https://api.plbls.fr/security', version: '0.1.0' }
const NOMS = ['security', 'aegis', 'estompe-api', 'web']
const DEMANDE = { id: 'd1', sub: 'kc-mallory', name: 'Mallory', permission: 'estompe:access', service: 'estompe', created_at: AT }
const permission = (key: string, label: string) => ({ name: `griffon:${key}`, key, label, category: '', description: '', resource_type: null, open_default: false, obsolete_at: null, rules_count: 0 })
const ROLE = { id: 'r1', name: 'Notes', description: '', system: null, accounts_count: 0, groups_count: 0, rules_count: 0 }

async function simuler(page: Page, moi: (r: Route) => Promise<void> = (r) => r.fulfill({ json: MOI })) {
  const ecrits: { methode: string; chemin: string; corps: unknown }[] = []
  let demandes = [DEMANDE]
  let livraison: unknown = null
  await page.route('**/api/**', (r) => {
    const q = r.request()
    const chemin = new URL(q.url()).pathname
    if (q.method() !== 'GET') ecrits.push({ methode: q.method(), chemin, corps: q.postDataJSON() })
    if (chemin === '/api/moi') return moi(r)
    if (chemin === '/api/attente') return r.fulfill({ json: { total: demandes.length, missing: [], access: demandes, reports: [], monitors: [], alerts: [] } })
    if (chemin === '/api/estompe/admin/acces/accounts/kc-mallory/access') { demandes = []; return r.fulfill({ json: { can_enter: true } }) }
    if (chemin === '/api/estompe/admin/acces/catalog') return r.fulfill({ json: { apps: [{ key: 'griffon', name: 'Griffon', permissions: [permission('access', 'Ouvrir Griffon')], resource_types: [] }] } })
    if (chemin === '/api/estompe/admin/acces/roles') return r.fulfill({ json: [ROLE] })
    if (chemin === '/api/estompe/admin/acces/roles/r1') return r.fulfill({ json: { ...ROLE, rules: [], bindings: [] } })
    if (chemin === '/api/deploiement/services') return r.fulfill({ json: { services: NOMS.map((name) => ({ uuid: name, name, running: true, status: 'running' })), order: [['security', 'aegis'], ['web']] } })
    if (chemin === '/api/deploiement/historique') return r.fulfill({ json: [] })
    if (chemin === '/api/deploiement/lancer') {
      const { steps } = q.postDataJSON() as { steps: string[][] }
      livraison = { finished: false, stopping: false, warning: null, tasks: steps.flatMap((e, i) => e.map((uuid) => ({ uuid, name: uuid, step: i + 1, state: i ? 'attente' : 'en-cours', message: null, seconds: null }))) }
      return r.fulfill({ status: 204 })
    }
    if (chemin === '/api/deploiement') return r.fulfill({ json: { current: livraison } })
    return r.fulfill({ status: 404, json: { error: 'not_found', message: 'Rien ici' } })
  })
  return ecrits
}

const glisser = async (page: Page, nom: string, x: number, y: number) => {
  const jeton = (await page.locator(`.med[aria-label="${nom}"] .rd`).boundingBox())!
  const plateau = (await page.locator('.ad-plateau').boundingBox())!
  await page.mouse.move(jeton.x + 28, jeton.y + 28)
  await page.mouse.down()
  await page.mouse.move(plateau.x + x * plateau.width, plateau.y + y * plateau.height, { steps: 10 })
  await page.mouse.up()
}

test('sans le rôle ou sans double authentification, rien ne s’ouvre', async ({ page }) => {
  let error = 'not_admin'
  await simuler(page, (r) => r.fulfill({ status: 403, json: { error, message: '', name: 'Sarah', gateway: MOI.gateway, plbls: MOI.plbls } }))
  await page.goto('/')
  await expect(page.getByRole('heading', { name: 'Ce compte n\'administre pas Plbls' })).toBeVisible()
  await expect(page.getByRole('navigation')).toHaveCount(0)
  error = 'second_factor'
  await page.reload()
  await expect(page.getByRole('heading', { name: 'Protège ton compte avant d\'entrer' })).toBeVisible()
})

test('l’accueil donne l’accès à une personne qui attend', async ({ page }) => {
  const ecrits = await simuler(page)
  await page.goto('/')
  await page.getByRole('button', { name: /^Donner l'accès : Mallory/ }).click()
  await expect(page.getByText('Rien n\'attend')).toBeVisible()
  expect(ecrits.map((e) => `${e.methode} ${e.chemin}`)).toContain('POST /api/estompe/admin/acces/accounts/kc-mallory/access')
})

test('un interrupteur donne un service à un rôle', async ({ page }) => {
  const ecrits = await simuler(page)
  await page.goto('/#/droits')
  await page.getByRole('checkbox', { name: 'Griffon' }).click()
  await page.getByRole('button', { name: 'Enregistrer' }).click()
  await expect.poll(() => ecrits.find((e) => e.methode === 'PUT')).toMatchObject({ chemin: '/api/estompe/admin/acces/roles/r1', corps: { name: 'Notes', rules: [{ permission: 'griffon:access', resource: '*', effect: 'allow' }] } })
})

test('le plateau : glisser change les étapes, lancer les envoie dans cet ordre', async ({ page }) => {
  const ecrits = await simuler(page)
  await page.goto('/#/deploiement')
  const plateau = page.locator('.ad-plateau')
  await expect(plateau).toHaveAttribute('aria-label', /Étape 1 : security, aegis\. Étape 2 : web/)
  await glisser(page, 'aegis', 0.5, 0.92)
  await expect(plateau).toHaveAttribute('aria-label', /Étape 1 : security\. Étape 2 : web/)
  await page.locator('.med[aria-label="estompe-api"]').press('Enter')
  await page.getByRole('button', { name: 'Nouvelle étape' }).click()
  await expect(plateau).toHaveAttribute('aria-label', /Étape 1 : security\. Étape 2 : web\. Étape 3 : estompe-api/)
  await page.getByRole('button', { name: 'Déployer 3 services' }).click()
  await expect(page.getByRole('heading', { name: 'Étape 1 sur 3' })).toBeVisible()
  expect(ecrits.at(-1)).toEqual({ methode: 'POST', chemin: '/api/deploiement/lancer', corps: { steps: [['security'], ['web'], ['estompe-api']] } })
})

test('axe : accueil, droits et déploiement', async ({ page }) => {
  await simuler(page)
  for (const h of ['/', '/#/droits', '/#/deploiement']) {
    await page.goto(h)
    await expect(page.locator('.ad-page')).toBeVisible()
    await page.waitForTimeout(400)
    const { violations } = await new AxeBuilder({ page }).analyze()
    expect(violations.map((v) => `${h} ${v.id} : ${v.nodes.map((n) => n.target).join(' | ')}`)).toEqual([])
  }
})

test('trophée : les paliers sont vérifiés, puis il est créé', async ({ page }) => {
  const ecrits = await simuler(page)
  const catalogue = { stats: [{ key: 'usage.active_seconds', label: 'temps actif', domain: 'usage', unit: 'seconds', shareable: true, tiers: true }], exploits: [], periods: ['month', 'all'] }
  await page.route('**/api/sablier/admin/catalogue', (r) => r.fulfill({ json: catalogue }))
  await page.route('**/api/sablier/admin/trophies', (r) => r.request().method() === 'POST' ? r.fallback() : r.fulfill({ json: [] }))
  await page.goto('/#/contenu/trophees/nouveau')
  const edition = page.getByRole('region', { name: 'Créer un trophée' })
  await edition.getByLabel('Nom').fill('Mélomane')
  await edition.getByLabel('Description').fill('Du temps actif, ce mois-ci.')
  await edition.getByRole('button', { name: 'Icône casque' }).click()
  await edition.getByLabel('Ce qui est compté').selectOption('usage.active_seconds')
  await edition.getByLabel('Période').selectOption('month')
  await edition.getByLabel('Palier 1').fill('10')
  await edition.getByRole('button', { name: 'Ajouter un palier' }).click()
  await edition.getByLabel('Palier 2').fill('5')
  await edition.getByRole('button', { name: 'Enregistrer' }).click()
  await expect(edition.getByText('Les paliers doivent être strictement croissants.')).toBeVisible()
  expect(ecrits.filter((e) => e.chemin.startsWith('/api/sablier/'))).toEqual([])
  await edition.getByLabel('Palier 2').fill('40,5')
  await edition.getByRole('button', { name: 'Enregistrer' }).click()
  await expect.poll(() => ecrits.at(-1)).toMatchObject({ methode: 'POST', chemin: '/api/sablier/admin/trophies', corps: { key: 'melomane', stat: 'usage.active_seconds', period: 'month', thresholds: [36_000, 145_800] } })
})

test('composants : le catalogue s’ouvre et tient dans la page', async ({ page }) => {
  await simuler(page)
  await page.setViewportSize({ width: 1024, height: 700 })
  await page.goto('/#/reglages/composants')
  await expect(page.getByRole('heading', { level: 2, name: 'Segments' })).toBeVisible()
  expect(await page.locator('.ad-page').evaluate((e) => e.scrollWidth - e.clientWidth)).toBe(0)
})
