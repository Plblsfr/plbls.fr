import AxeBuilder from '@axe-core/playwright'
import { expect, type Page, test } from '@playwright/test'

async function simuler(page: Page) {
  await page.route('**/api/status', (route) => {
    const jours = [{ date: '2026-12-21', total: 100, ok: 100, latency_ms: 40 }, { date: '2026-12-22', total: 100, ok: 50, latency_ms: 60 }]
    const monitors = [
      { id: 1, name: 'Site', group: 'Web', state: 'up', since: null, latency_ms: 42, days: jours },
      { id: 2, name: 'Vocal', group: 'Estompe', state: 'down', since: new Date(Date.now() - 600_000).toISOString(), latency_ms: null, days: [] },
    ]
    return route.fulfill({ json: { today: '2026-12-22', history_days: 90, updated_at: new Date().toISOString(), monitors, incidents: [{ id: 1, monitor_id: 2, name: 'Vocal', started_at: new Date(Date.now() - 600_000).toISOString(), ended_at: null }] } })
  })
}

const accessible = async (page: Page) => expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([])

test('page publique : bilan, disponibilité et incidents', async ({ page }) => {
  await simuler(page)
  await page.goto('/')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('1 service en panne')
  await expect(page.getByText(/75 %\s*sur 2 jours/)).toBeVisible()
  await expect(page.getByText('en cours depuis 10 min')).toBeVisible()
  const frise = page.getByRole('slider', { name: /Site/ })
  await frise.press('ArrowLeft')
  await expect(frise).toHaveAttribute('aria-valuetext', /21 décembre : 100 %, 40 ms/)
  await accessible(page)
})
