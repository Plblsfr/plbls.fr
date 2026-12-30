import AxeBuilder from '@axe-core/playwright'
import { expect, type Page, test } from '@playwright/test'

const MOI = { sub: 'kc-camille', name: 'Camille', plbls: 'https://exemple.fr', gateway: 'https://api.exemple.fr/security', lock_minutes: 10, version: '0.1.0' }
const colonne = (name: string, c = {}) => ({ name, type: 'text', required: false, default: null, computed: false, automatic: false, ...c })
const TABLE = { kind: 'r', columns: [colonne('id', { type: 'bigint', required: true }), colonne('nom')], key: ['id'], indexes: [{ name: 'notes_pkey', definition: 'CREATE UNIQUE INDEX …' }], constraints: [] }

async function simuler(page: Page) {
  const ordres: string[] = []
  let prouve = false
  await page.route('**/api/**', (r) => {
    const q = r.request()
    const chemin = decodeURIComponent(new URL(q.url()).pathname)
    if (chemin === '/api/moi') return r.fulfill({ json: MOI })
    if (chemin === '/api/attente') return r.fulfill({ json: { total: 0, missing: [], access: [], reports: [], monitors: [], alerts: [] } })
    if (chemin === '/api/verrou/defi') return r.fulfill({ json: { passkey: null, otp: true } })
    if (chemin === '/api/verrou') { prouve = true; return r.fulfill({ status: 204 }) }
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

for (const adresse of ['/#/bases', '/#/bases/principal/carnet', '/#/bases/principal/carnet/public/notes']) {
  test(`accessible : ${adresse}`, async ({ page }) => {
    await simuler(page)
    await page.goto(adresse)
    await expect(page.locator('.pg :is(li, tr)').first()).toBeVisible()
    expect((await new AxeBuilder({ page }).analyze()).violations.map((v) => `${v.id} ${v.nodes[0].html}`)).toEqual([])
  })
}
