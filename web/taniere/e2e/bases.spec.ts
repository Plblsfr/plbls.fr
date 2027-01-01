import AxeBuilder from '@axe-core/playwright'
import { expect, type Page, test } from '@playwright/test'

const MOI = { sub: 'kc-camille', name: 'Camille', plbls: 'https://exemple.fr', gateway: 'https://api.exemple.fr/security', lock_minutes: 10, version: '0.1.0' }
const colonne = (name: string, c = {}) => ({ name, type: 'text', required: false, default: null, computed: false, automatic: false, ...c })
const TABLE = { kind: 'r', columns: [colonne('id', { type: 'bigint', required: true }), colonne('nom')], key: ['id'], indexes: [{ name: 'notes_pkey', definition: 'CREATE UNIQUE INDEX …' }], constraints: [] }

async function simuler(page: Page) {
  const ordres: string[] = []
  let prouve = false
  const essais: string[] = []
  let lectures = 0
  await page.route('**/api/**', (r) => {
    const q = r.request()
    const chemin = decodeURIComponent(new URL(q.url()).pathname)
    if (chemin === '/api/moi') return r.fulfill({ json: MOI })
    if (chemin === '/api/attente') return r.fulfill({ json: { total: 0, missing: [], access: [], requests: [], reports: [], monitors: [], alerts: [] } })
    if (chemin === '/api/verrou/defi') return r.fulfill({ json: { passkey: null, otp: true } })
    if (chemin === '/api/verrou') { prouve = true; return r.fulfill({ status: 204 }) }
    if (chemin === '/api/essais/principal') {
      const copies = [{ source: 'maison-0/postgres-abc', size: 90_000_000, made_at: '2026-12-30T03:15:00Z' }]
      const essai = { source: copies[0].source, copy_made_at: copies[0].made_at, started_at: '2026-12-30T20:00:00Z', finished_at: null, step: 'restauration', error: null, databases: [], cleaned: false }
      if (q.method() === 'POST' && !prouve) return r.fulfill({ status: 403, json: { error: 'proof_required', message: 'Confirme.' } })
      if (q.method() === 'POST') { essais.push(q.postDataJSON().source); lectures = 0; return r.fulfill({ status: 202, json: {} }) }
      if (!essais.length) return r.fulfill({ json: { copies, last: null } })
      return r.fulfill({ json: lectures++ ? { copies, last: { ...essai, finished_at: '2026-12-30T20:03:00Z', cleaned: true, databases: [{ name: 'carnet', state: 'ok', tables: 12, rows: 3400, live_tables: 13 }, { name: 'photos', state: essais.length > 1 ? 'missing' : 'ok', tables: 4, rows: 80, live_tables: 4 }] } } : { copies: [], last: essai } })
    }
    if (chemin === '/api/postgres') return r.fulfill({ json: [{ name: 'principal', base: 'postgres', error: null, databases: [{ name: 'carnet', owner: 'camille', size: 8_000_000 }] }, { name: 'medias', base: 'postgres', error: 'Ce serveur ne répond pas.', databases: [] }] })
    if (q.method() === 'POST') {
      if (!prouve) return r.fulfill({ status: 403, json: { error: 'proof_required', message: 'Confirme.' } })
      ordres.push((q.postDataJSON() as { sql: string }).sql)
      return r.fulfill({ json: [{ columns: [], rows: [], more: false, affected: 1 }] })
    }
    if (chemin === '/api/postgres/principal/carnet') return r.fulfill({ json: [{ name: 'public', tables: [{ name: 'notes', kind: 'r', rows: 2, size: 8192 }] }] })
    if (chemin.endsWith('/lignes')) return r.fulfill({ json: { rows: [['1', 'Courses'], ...(q.url().includes('key=') ? [] : [['2', null]])], more: false, page_size: 100 } })
    if (chemin === '/api/postgres/principal/carnet/public/notes') return r.fulfill({ json: TABLE })
    return r.fulfill({ json: [] })
  })
  return ordres
}

test('une ligne se modifie après une nouvelle preuve, demandée une seule fois', async ({ page }) => {
  const ordres = await simuler(page)
  await page.goto('/#/bases')
  await expect(page.getByText('Ce serveur ne répond pas.')).toBeVisible()
  await page.getByRole('link', { name: 'carnet' }).click()
  await page.getByRole('link', { name: 'notes' }).click()
  await page.getByRole('button', { name: 'Modifier la ligne 1' }).click()
  await page.getByLabel('nom text').fill("L'eau")
  await page.getByRole('button', { name: 'Enregistrer' }).click()

  const preuve = page.getByRole('dialog', { name: 'Confirme que c’est bien toi' })
  await preuve.getByRole('button', { name: 'Fermer' }).click()
  await expect(preuve).toBeHidden()
  expect(ordres).toEqual([])
  await expect(page.getByLabel('nom text')).toHaveValue("L'eau")

  await page.getByRole('button', { name: 'Enregistrer' }).click()
  await preuve.getByLabel('Mot de passe').fill('secret')
  await preuve.getByLabel('Code de double authentification').fill('123456')
  await preuve.getByRole('button', { name: 'Confirmer avec le code' }).click()
  await expect(page.getByText('Ligne modifiée')).toBeVisible()
  expect(ordres).toEqual([`UPDATE "public"."notes" SET "nom" = 'L''eau' WHERE "id" = '1'`])

  await page.getByRole('button', { name: 'Actions sur notes' }).click()
  await page.getByRole('menuitem', { name: 'Supprimer' }).click()
  await expect(page.getByRole('button', { name: 'Supprimer', exact: true })).toBeDisabled()
  await page.getByLabel('Écris son nom').fill('notes')
  await page.getByRole('button', { name: 'Supprimer', exact: true }).click()
  await expect(page.getByText('Table supprimée')).toBeVisible()
  expect(ordres[1]).toBe('DROP TABLE "public"."notes"')
})

test('une copie s’essaie et son résultat se lit, bon ou mauvais', async ({ page }) => {
  await simuler(page)
  await page.goto('/#/bases')
  await page.getByRole('button', { name: 'Sauvegarde' }).click()
  const essayer = async (prouver = false) => {
    await page.getByRole('button', { name: 'Essayer cette copie' }).click()
    await page.getByRole('dialog').getByRole('button', { name: 'Essayer', exact: true }).click()
    if (prouver) {
      await page.getByLabel('Mot de passe').fill('secret')
      await page.getByLabel('Code de double authentification').fill('123456')
      await page.getByRole('button', { name: 'Confirmer avec le code' }).click()
    }
    await expect(page.getByText('Restauration de la copie.')).toBeVisible()
  }
  await essayer(true)
  await expect(page.getByText('Cette copie se restaure bien')).toBeVisible()
  await expect(page.getByText(/2 bases, 16 tables, 3\s480 lignes/)).toBeVisible()
  await page.getByText('Détail par base').click()
  await expect(page.getByText(/12 tables \(13 aujourd’hui\)/)).toBeVisible()
  expect((await new AxeBuilder({ page }).analyze()).violations.map((v) => `${v.id} ${v.nodes[0].html}`)).toEqual([])
  await essayer()
  await expect(page.getByRole('alert').filter({ hasText: 'photos : absente de la copie' })).toBeVisible()
})

test('une base se supprime depuis sa fiche, et une adresse périmée le dit', async ({ page }) => {
  const ordres = await simuler(page)
  await page.goto('/#/bases/principal/carnet')
  await page.getByRole('button', { name: 'Actions sur carnet' }).click()
  await page.getByRole('menuitem', { name: 'Supprimer' }).click()
  await page.getByLabel('Écris le nom de la base').fill('carnet')
  await page.getByRole('button', { name: 'Supprimer', exact: true }).click()
  await page.getByLabel('Mot de passe').fill('secret')
  await page.getByLabel('Code de double authentification').fill('123456')
  await page.getByRole('button', { name: 'Confirmer avec le code' }).click()
  await expect(page.getByText('Base supprimée')).toBeVisible()
  expect(ordres).toEqual(['DROP DATABASE "carnet"'])
  await expect(page).toHaveURL(/#\/bases$/)
  await page.goto('/#/bases/principal/disparue')
  await expect(page.getByText('Cette base est introuvable.')).toBeVisible()
})

for (const adresse of ['/#/bases', '/#/bases/principal/carnet', '/#/bases/principal/carnet/public/notes']) {
  test(`accessible : ${adresse}`, async ({ page }) => {
    await simuler(page)
    await page.goto(adresse)
    await expect(page.locator('.pg :is(li, tr):visible').first()).toBeVisible()
    expect((await new AxeBuilder({ page }).analyze()).violations.map((v) => `${v.id} ${v.nodes[0].html}`)).toEqual([])
  })
}
