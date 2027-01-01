import AxeBuilder from '@axe-core/playwright'
import { expect, type Request, test } from '@playwright/test'

const MOI = { sub: 'kc-camille', name: 'Camille', plbls: 'https://plbls.exemple.fr', gateway: 'https://api.exemple.fr/security', version: '0.1.0' }
const LE = '2026-12-30T'
const BASE = { source: 'vps', level: 'INFO', target: 'vps', request: null, method: null, path: null, route: null, status: null, duration_ms: null, ip: null, agent: null, user: null, seen: null, ended_at: null }
const LIGNES = [
  { ...BASE, at: `${LE}09:13:36Z`, message: 'connexion SSH', ip: '100.64.0.2', details: { genre: 'ssh', methode: 'password', objet: 'camille', session: '42', appareil: 'telephone' }, seen: { before: 14, since: '2026-12-02T18:00:00Z' }, ended_at: `${LE}09:25:40Z` },
  { ...BASE, at: `${LE}09:12:00Z`, level: 'WARN', message: 'ajout : port ouvert', details: { objet: '*:4444/tcp (nc)' } },
  { ...BASE, at: `${LE}08:40:00Z`, message: 'connexion SSH', ip: '203.0.113.7', details: { genre: 'ssh', methode: 'publickey', objet: 'root', session: '40', cle: 'SHA256:abc' }, seen: { before: 0, since: `${LE}08:40:00Z` } },
  { ...BASE, at: `${LE}08:30:00Z`, message: 'connexions SSH ratées', details: { genre: 'ssh_ratee', nombre: 12, adresses: 3, principales: '198.51.100.4 (9)' } },
  { ...BASE, at: `${LE}08:20:00Z`, message: 'commande sudo', details: { genre: 'sudo', objet: 'camille', vers: 'root', programme: '/usr/bin/docker' } },
  { ...BASE, at: `${LE}08:10:00Z`, message: 'docker compose --file /srv/plbls/docker-compose.exemple.yml logs --follow sentinelle-api', details: { genre: 'commande', objet: 'camille', vers: 'root', dossier: '/srv/plbls' } },
  { ...BASE, at: '2026-12-29T20:00:00Z', source: 'tirelire', level: 'ERROR', target: 'requete', message: 'requête en échec', request: 'r1', method: 'GET', path: '/notes/1', route: '/notes/{id}', status: 500, duration_ms: 12.5, ip: '203.0.113.9', user: 'kc-camille', details: null },
].map((l, i) => ({ id: 90 - i, ...l }))

test('le journal se lit sur un téléphone, avec ce qui est nouveau et ce qui est habituel', async ({ page }) => {
  await page.clock.setFixedTime(new Date(`${LE}09:28:00Z`))
  await page.setViewportSize({ width: 390, height: 844 })
  await page.route('**/api/**', (r) => {
    const chemin = new URL(r.request().url()).pathname
    if (chemin === '/api/moi') return r.fulfill({ json: MOI })
    if (chemin === '/api/attente') return r.fulfill({ json: { total: 0, missing: [], access: [], requests: [], reports: [], monitors: [], alerts: [] } })
    if (chemin === '/api/sentinelle/overview') return r.fulfill({ json: { period: '24h', step: 900, anomalies: [{ id: 1, rule: 'ssh', subject: '203.0.113.7', account: false, title: 'Connexion SSH au VPS depuis 203.0.113.7', detail: '', since: LIGNES[2].at, last: LIGNES[2].at, count: 1, once: true, active: false }], services: [], points: [], errors: [] } })
    if (chemin === '/api/sentinelle/logs') return r.fulfill({ json: { more: false, logs: LIGNES, retention: { routine_days: 7, days: 30 } } })
    return r.fulfill({ status: 404, json: { error: 'not_found', message: '' } })
  })
  await page.goto('/#/securite/journal')
  await expect(page.getByRole('link', { name: /^1 alerte depuis 24 heures/ })).toBeVisible()
  const ssh = page.locator('details').first()
  await expect(ssh).toContainText('depuis telephone (Tailscale) · par mot de passe · pendant 12 minutes')
  await expect(ssh).toContainText('Adresse connue')
  await ssh.locator('summary').click()
  await expect(ssh.getByText('14 connexions avant celle-ci')).toBeVisible()
  await expect(page.locator('details').nth(2)).toContainText('Nouvelle adresse')
  await expect(page.locator('details').nth(5)).toContainText('par camille · en tant que root · dans /srv/plbls')
  await expect(page.getByRole('heading', { name: 'Hier' })).toBeVisible()
  const demande = page.waitForRequest((q: Request) => q.url().includes('during='))
  await ssh.getByRole('button', { name: 'Ce qui a été fait pendant' }).click()
  expect(new URL((await demande).url()).search).toBe('?during=90')
  await expect(page.getByText('Pendant une connexion SSH')).toBeVisible()
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([])
})

test('une adresse se bannit depuis le journal, avec un second avis pour celle d’un administrateur, et se débannit dans son onglet', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  let bans: unknown[] = []
  const envois: unknown[] = []
  await page.route('**/api/**', (r) => {
    const q = r.request()
    const chemin = new URL(q.url()).pathname
    if (chemin === '/api/moi') return r.fulfill({ json: MOI })
    if (chemin === '/api/attente') return r.fulfill({ json: { total: 0, missing: [], access: [], requests: [], reports: [], monitors: [], alerts: [] } })
    if (chemin === '/api/sentinelle/overview') return r.fulfill({ json: { period: '24h', step: 900, anomalies: [], services: [{ source: 'vps', requests: 0, errors: 0, refused: 0, p95_ms: null, last: LIGNES[0].at }], points: [], errors: [] } })
    if (chemin === '/api/sentinelle/logs') return r.fulfill({ json: { more: false, logs: LIGNES, retention: { routine_days: 7, days: 30 } } })
    if (chemin === '/api/sentinelle/flaws') return r.fulfill({ json: { elements: [], flaws: [] } })
    if (chemin === '/api/sentinelle/bans') {
      if (q.method() === 'DELETE') { bans = []; return r.fulfill({ status: 204 }) }
      if (q.method() === 'POST') {
        const corps = q.postDataJSON()
        envois.push(corps)
        if (!corps.force) return r.fulfill({ status: 409, json: { error: 'admin_address', message: '' } })
        bans = [{ ip: corps.ip, reason: corps.reason, by: 'kc-camille', at: LIGNES[0].at, removing: false, applied: true, vps: false, error: '' }]
      }
      return r.fulfill({ json: { bans } })
    }
    return r.fulfill({ status: 404, json: { error: 'not_found', message: '' } })
  })
  await page.goto('/#/securite/journal')
  const lignes = page.locator('details')
  await lignes.first().locator('summary').click()
  await expect(lignes.first().getByRole('button', { name: /^Bannir/ })).toHaveCount(0)
  await lignes.nth(2).locator('summary').click()
  await lignes.nth(2).getByRole('button', { name: 'Bannir 203.0.113.7' }).click()
  await page.getByRole('button', { name: 'Bannir', exact: true }).click()
  await page.getByRole('button', { name: 'Bannir quand même' }).click()
  await expect(lignes.nth(2).getByText('Bannie')).toBeVisible()
  expect(envois).toEqual([false, true].map((force) => ({ ip: '203.0.113.7', reason: 'Connexion SSH de root', force })))
  await page.goto('/#/securite/bannies')
  await expect(page.getByRole('button', { name: 'Débannir 203.0.113.7' })).toBeVisible()
  await expect(page.getByText('En attente sur le VPS')).toBeVisible()
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([])
  await page.getByRole('button', { name: 'Débannir 203.0.113.7' }).click()
  await expect(page.getByText('Aucune adresse bannie.')).toBeVisible()
})

test('Sécurité : chaque onglet s’ouvre, et un service mène à ses lignes', async ({ page }) => {
  await page.route('**/api/**', (r) => {
    const chemin = new URL(r.request().url()).pathname
    if (chemin === '/api/moi') return r.fulfill({ json: MOI })
    if (chemin === '/api/attente') return r.fulfill({ json: { total: 0, missing: [], access: [], requests: [], reports: [], monitors: [], alerts: [] } })
    if (chemin === '/api/sentinelle/overview') return r.fulfill({ json: { period: '24h', step: 900, anomalies: [], services: [{ source: 'aegis', requests: 4, errors: 0, refused: 0, p95_ms: 12, last: LIGNES[0].at }, { source: 'tirelire', requests: 9, errors: 2, refused: 1, p95_ms: 30, last: LIGNES[0].at }], points: [], errors: [] } })
    if (chemin === '/api/sentinelle/logs') return r.fulfill({ json: { more: false, logs: LIGNES, retention: { routine_days: 7, days: 30 } } })
    if (chemin === '/api/sentinelle/flaws') return r.fulfill({ json: { elements: [{ name: 'web', at: LIGNES[0].at, stale: false }], flaws: [] } })
    if (chemin === '/api/sentinelle/bans') return r.fulfill({ json: { bans: [] } })
    if (chemin.endsWith('/catalog')) return r.fulfill({ json: { apps: [] } })
    if (chemin.endsWith('/audit')) return r.fulfill({ json: [] })
    return r.fulfill({ status: 404, json: { error: 'not_found', message: '' } })
  })
  await page.goto('/#/securite')
  const services = page.locator('#contenu li a')
  await expect(services.first()).toContainText('Tirelire')
  const onglet = async (nom: string, vu: string) => {
    await page.getByRole('navigation', { name: 'Sécurité' }).getByRole('link', { name: nom }).click()
    await expect(page.getByText(vu)).toBeVisible()
    expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([])
  }
  await onglet('Adresses bannies', 'Aucune adresse bannie.')
  await onglet('Failles', 'Aucune faille grave ou critique connue.')
  await onglet('Administration', 'Aucune modification.')
  await onglet('État', 'Rien d’anormal')
  await services.first().click()
  await expect(page.getByLabel('Service', { exact: true })).toHaveValue('tirelire')
})
