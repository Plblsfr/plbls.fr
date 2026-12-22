import AxeBuilder from '@axe-core/playwright'
import { expect, type Page, test } from '@playwright/test'

const surveillance = (id: number, plus = {}) => ({ id, name: `Service ${id}`, group: 'Web', kind: 'http', target: `https://s${id}.fr`, expected_status: null, expected_text: null, interval_s: 60, timeout_s: 10, public: true, active: true, state: 'up', since: null, latency_ms: 42, error: null, checked_at: new Date().toISOString(), ...plus })

async function simuler(page: Page, moi: { status: number; admin?: boolean }) {
  let liste = [surveillance(1)]
  const envois: { methode: string; corps: unknown }[] = []
  await page.route('**/api/**', async (route) => {
    const r = route.request()
    const chemin = new URL(r.url()).pathname
    const corps = r.postDataJSON()
    if (chemin === '/api/config') return route.fulfill({ json: { gateway_url: 'https://gateway.test' } })
    if (chemin === '/api/me') return route.fulfill({ status: moi.status, json: { name: 'Alice', permissions: { admin: !!moi.admin } } })
    if (chemin === '/api/status') {
      const jours = [{ date: '2026-12-21', total: 100, ok: 100, latency_ms: 40 }, { date: '2026-12-22', total: 100, ok: 50, latency_ms: 60 }]
      const monitors = [
        { id: 1, name: 'Site', group: 'Web', state: 'up', since: null, latency_ms: 42, days: jours },
        { id: 2, name: 'Vocal', group: 'Estompe', state: 'down', since: new Date(Date.now() - 600_000).toISOString(), latency_ms: null, days: [] },
      ]
      return route.fulfill({ json: { today: '2026-12-22', updated_at: new Date().toISOString(), monitors, incidents: [{ id: 1, monitor_id: 2, name: 'Vocal', started_at: new Date(Date.now() - 600_000).toISOString(), ended_at: null }] } })
    }
    if (r.method() !== 'GET') envois.push({ methode: r.method(), corps })
    if (r.method() === 'POST') {
      if (corps.name === 'Refusé') return route.fulfill({ status: 400, json: { error: 'invalid', message: 'nom refusé' } })
      liste = [...liste, surveillance(2, { ...corps, state: 'pending' })]
      return route.fulfill({ status: 201, json: liste[1] })
    }
    if (r.method() === 'PUT') {
      liste = [surveillance(1, { ...corps, state: corps.active ? 'pending' : 'paused' })]
      return route.fulfill({ json: liste[0] })
    }
    if (r.method() === 'DELETE') {
      liste = []
      return route.fulfill({ status: 204 })
    }
    return route.fulfill({ json: liste })
  })
  return envois
}

const accessible = async (page: Page) => expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([])

test('page publique : bilan, disponibilité et incidents', async ({ page }) => {
  await simuler(page, { status: 401 })
  await page.goto('/')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('1 service en panne')
  await expect(page.getByText(/75 %\s*sur 2 jours/)).toBeVisible()
  await expect(page.getByText('en cours depuis 10 min')).toBeVisible()
  const frise = page.getByRole('slider', { name: /Site/ })
  await frise.press('ArrowLeft')
  await expect(frise).toHaveAttribute('aria-valuetext', /21 décembre : 100 %, 40 ms/)
  await accessible(page)
})

test('administration fermée sans session ou sans permission', async ({ page }) => {
  await simuler(page, { status: 401 })
  await page.goto('/admin')
  await expect(page.getByRole('link', { name: 'Se connecter' })).toHaveAttribute('href', /^https:\/\/gateway\.test\/auth\/login\?redirect=.*%2Fadmin$/)
  await page.unrouteAll()
  await simuler(page, { status: 200 })
  await page.reload()
  await expect(page.getByText('Accès refusé')).toBeVisible()
})

test('ajouter, mettre en pause puis supprimer', async ({ page }) => {
  const envois = await simuler(page, { status: 200, admin: true })
  await page.goto('/admin')
  await accessible(page)
  await page.getByRole('button', { name: 'Ajouter' }).click()
  const fenetre = page.getByRole('dialog')
  await accessible(page)
  await fenetre.getByLabel('Nom').fill('Refusé')
  await fenetre.getByLabel('Adresse').fill('https://plbls.fr')
  await fenetre.getByRole('button', { name: 'Ajouter' }).click()
  await expect(fenetre.getByRole('alert')).toContainText('nom refusé')
  await fenetre.getByLabel('Nom').fill('Accueil')
  await fenetre.getByLabel('Code HTTP attendu').fill('200')
  await fenetre.getByRole('button', { name: 'Ajouter' }).click()
  await expect(fenetre).toBeHidden()
  await expect(page.getByRole('button', { name: 'Modifier Accueil' })).toBeVisible()
  expect(envois.at(-1)?.corps).toMatchObject({ name: 'Accueil', kind: 'http', target: 'https://plbls.fr', expected_status: 200, interval_s: 60, public: true, active: true })

  await page.getByRole('button', { name: 'Mettre en pause Service 1' }).click()
  await expect(page.getByText('En pause', { exact: true })).toBeVisible()
  expect(envois.at(-1)).toMatchObject({ methode: 'PUT', corps: { active: false } })

  await page.getByRole('button', { name: 'Supprimer Service 1' }).click()
  await page.getByRole('button', { name: 'Supprimer', exact: true }).click()
  await expect(page.getByText('Aucune surveillance')).toBeVisible()
})
