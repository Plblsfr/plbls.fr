import { expect, test, type Page } from '@playwright/test'
import { serveurTirelire, simulerTirelire } from './faux-tirelire'

const pdf = (name: string) => ({ name, mimeType: 'application/pdf', buffer: Buffer.from('%PDF-1.4 essai') })
const entree = (page: Page) => page.getByRole('link', { name: 'Tirelire, comptes' })
const centre = (page: Page) => page.locator('.tir-centre')
const tableau = (page: Page) => page.getByRole('region', { name: 'Dépenses par catégorie' })
const carte = (page: Page) => page.getByRole('region', { name: 'Dépense à classer' })
const releve = (page: Page) => page.locator('.tir input[type="file"]').first()
const demanderToujours = 'Toujours me demander pour ce commerçant'
const telephone = (page: Page) => page.setViewportSize({ width: 390, height: 844 })
const menu = async (page: Page) => {
  await page.getByRole('navigation', { name: 'Onglets' }).getByRole('button', { name: 'Menu' }).click()
  return page.getByRole('navigation', { name: 'Tirelire', exact: true })
}

test('sans tirelire:access, pas de section ; un lien direct propose de demander l’accès', async ({ page }) => {
  await simulerTirelire(page, { tirelire: false })
  await page.goto('/')
  await expect(page.getByRole('link', { name: 'Le Salon' })).toBeVisible()
  await expect(entree(page)).toHaveCount(0)
  await page.goto('/#/tirelire/evolution')
  await expect(page.getByRole('heading', { name: /pas encore accès à Tirelire/ })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Demander l\'accès' })).toBeVisible()
})

test('Tirelire arrêté : l’app démarre, garde l’icône, le dit, et la page revient seule', async ({ page }) => {
  const srv = serveurTirelire()
  srv.arrete = true
  await simulerTirelire(page, {}, srv)
  await page.goto('/')
  await expect(page.getByRole('link', { name: 'Le Salon' })).toBeVisible()
  await entree(page).click()
  await expect(page.getByRole('heading', { name: 'Tirelire ne répond pas' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Réessayer' })).toBeVisible()
  srv.arrete = false
  await expect(page.getByRole('heading', { name: 'Tirelire ne répond pas' })).toHaveCount(0, { timeout: 15_000 })
})

test('premier lancement : import avec les trois issues, puis les questions', async ({ page }) => {
  const srv = await simulerTirelire(page)
  await page.goto('/')
  await entree(page).click()
  await telephone(page)
  await expect(page.getByRole('heading', { name: 'Aucune opération pour l’instant' })).toBeVisible()
  await page.getByRole('link', { name: 'Relier ma banque ou importer un relevé' }).click()
  await expect(page).toHaveURL(/#\/tirelire\/import$/)
  await expect(page.getByRole('heading', { name: 'Ajoute tes dépenses' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Relier ma banque' })).toBeVisible()
  await expect(page.getByRole('region', { name: 'Relevés importés' })).toHaveCount(0)

  await releve(page).setInputFiles([pdf('releve-2026-10.pdf'), pdf('releve-2026-11.pdf')])
  await expect(page.getByRole('heading', { name: '2 fichiers traités' })).toBeVisible()
  await releve(page).setInputFiles([pdf('releve-2026-11.pdf'), pdf('releve-2026-08-refus.pdf'), pdf('releve-2026-09.pdf')])
  await expect(page.getByRole('heading', { name: '3 fichiers traités' })).toBeVisible()
  await expect(page.getByRole('list', { name: 'Bilan de l’import' }).getByRole('listitem')).toHaveText(['1 importé', '1 déjà importé', '1 refusé'])
  const refus = page.getByRole('region', { name: 'Fichier refusé : releve-2026-08-refus.pdf' })
  await expect(refus.getByRole('alert')).toContainText('Le contrôle a échoué')
  await expect(refus.getByRole('row').nth(1)).toHaveText(/Débits\s*2\s318,45\s€\s*2\s391,25\s€\s*−72,80\s€/)
  await expect(refus.getByRole('list', { name: 'Lignes non reconnues' })).toContainText('page 2')
  await expect(page.getByRole('region', { name: 'Fichier déjà importé : releve-2026-11.pdf' })).toContainText('rien n’a été ajouté')
  await expect(page.getByRole('region', { name: 'Relevés importés' }).getByRole('listitem')).toHaveCount(3)
  expect(srv.releves.map((r) => r.number)).toEqual([11, 10, 9])

  await page.getByRole('link', { name: 'Classer 3 dépenses' }).click()
  await expect(page).toHaveURL(/#\/tirelire\/questions$/)
  await expect(page.getByText('1 sur 3')).toBeVisible()
})

test('accueil : périodes, anneau, écarts, détail d’une catégorie et reclassement', async ({ page }) => {
  const srv = await simulerTirelire(page, {}, serveurTirelire(true))
  await telephone(page)
  await page.goto('/#/tirelire')
  await expect(page.getByRole('heading', { level: 1, name: 'Novembre 2026' })).toBeVisible()
  await expect(page.getByText('en cours · relevés jusqu’au 26 nov.')).toBeVisible()
  await expect(centre(page)).toContainText('dépensé')
  await expect(page.locator('.tir-compare')).toContainText('par rapport au 26 octobre')
  await expect(page.locator('.tir-tableau-tete')).toContainText('au 26 oct.')
  await expect(page.getByRole('img', { name: /^Répartition des dépenses de novembre 2026 : Logement 780 €/ })).toBeVisible()
  const aClasser = page.getByRole('link', { name: /à classer/ })
  await expect(aClasser).toContainText('94 € à classer')
  await expect(aClasser).toContainText('3 dépenses, la partie hachurée')
  await expect((await menu(page)).getByRole('link', { name: 'Mois' })).toHaveAttribute('aria-current', 'page')
  await page.keyboard.press('Escape')

  await tableau(page).getByRole('link', { name: /^Restaurants/ }).hover()
  await expect(centre(page)).toContainText('Restaurants')
  await page.mouse.move(0, 0)
  await expect(centre(page)).toContainText('dépensé')

  await page.getByRole('link', { name: 'Période précédente : Octobre 2026' }).click()
  await expect(page).toHaveURL(/#\/tirelire\/mois\/2026-10-01$/)
  await expect(page.getByRole('heading', { level: 1, name: 'Octobre 2026' })).toBeVisible()
  await expect(page.getByRole('link', { name: /à classer/ })).toContainText('3 dépenses à classer')
  await page.getByRole('link', { name: 'Période suivante : Novembre 2026' }).click()
  await expect(page).toHaveURL(/#\/tirelire$/)

  await page.setViewportSize({ width: 390, height: 500 })
  const transport = tableau(page).getByRole('link', { name: /^Transport/ })
  await transport.scrollIntoViewIfNeeded()
  const place = () => page.locator('.tir-defile').evaluate((e) => e.scrollTop)
  const depart = await place()
  expect(depart).toBeGreaterThan(0)
  await transport.click()
  await expect(page).toHaveURL(/#\/tirelire\/categorie\/transport\?periode=2026-11-01$/)
  await page.goBack()
  await expect(page).toHaveURL(/#\/tirelire$/)
  await expect.poll(place).toBe(depart)
  await transport.click()
  await expect(page.getByRole('heading', { level: 1, name: 'Transport' })).toBeVisible()
  await expect(page.getByText(/% des dépenses · moyenne des \d derniers mois/)).toBeVisible()
  const garage = page.getByRole('button', { name: /Garage Ouest/ })
  await garage.click()
  await page.getByRole('radio', { name: 'Tout « Garage Ouest »' }).check()
  await page.getByRole('group', { name: 'Nouvelle catégorie' }).getByRole('button', { name: 'Divers' }).click()
  await expect(page.getByText('Aucune dépense sur cette période.')).toBeVisible()
  expect(srv.appels.find((a) => a.methode === 'PUT' && a.chemin.endsWith('/category'))?.corps).toEqual({ category: 'divers', scope: 'merchant' })
  await page.getByRole('link', { name: 'Retour au mois' }).click()
  await expect(tableau(page).getByRole('link', { name: /^Divers/ })).toBeVisible()
  await expect(tableau(page).getByRole('link', { name: /^Transport/ })).toHaveCount(0)
})

test('questions : une carte à la fois, case « toujours me demander », autre catégorie, tout est classé', async ({ page }) => {
  const srv = await simulerTirelire(page, {}, serveurTirelire(true))
  await telephone(page)
  await page.goto('/#/tirelire')
  await page.getByRole('link', { name: /à classer/ }).click()
  await expect(page.getByText('1 sur 3')).toBeVisible()
  await expect(carte(page).getByRole('heading', { name: 'Sarl Kerjean' })).toBeVisible()
  await expect(carte(page)).toContainText('23,00 €')
  await expect(carte(page)).toContainText('Tirelire ne connaît pas ce commerçant.')
  const demander = page.getByRole('checkbox', { name: /Toujours me demander/ })
  await expect(demander).not.toBeChecked()
  await expect(page.locator('.tir-q-idee')).toHaveCount(0)
  await page.getByRole('group', { name: 'Toutes les catégories' }).getByRole('button', { name: 'Restaurants' }).click()
  await expect(page.getByText('2 sur 3')).toBeVisible()
  expect(srv.appels.filter((a) => a.methode === 'POST' && a.chemin.startsWith('/questions/')).map((a) => a.corps)).toEqual([{ category: 'restaurants', scope: 'merchant' }])

  await expect(carte(page).getByRole('heading', { name: 'Relais Plerneuf' })).toBeVisible()
  await expect(carte(page)).toContainText('Ce commerce vend plusieurs choses.')
  await expect(page.locator('.tir-q-idee')).toHaveText('Transport')
  const grille = page.getByRole('group', { name: 'Toutes les catégories' })
  await expect(grille.getByRole('button', { name: 'Transport' })).toHaveCount(0)
  await expect(demander).not.toBeChecked()
  await page.getByText(demanderToujours).click()
  await expect(demander).toBeChecked()
  await page.locator('.tir-q-idee').click()
  await expect(page.getByText('3 sur 3')).toBeVisible()
  expect(srv.appels.some((a) => a.methode === 'PATCH' && a.chemin === '/merchants/17')).toBe(true)
  expect(srv.appels.filter((a) => a.methode === 'POST' && a.chemin.startsWith('/questions/')).at(-1)?.corps).toEqual({ category: 'transport', scope: 'operation' })
  await expect(carte(page)).toContainText('12,40 €')
  await expect(demander).toBeChecked()
  await grille.getByRole('button', { name: 'Logement' }).click()
  await expect(page.getByRole('heading', { name: 'Tout est classé' })).toBeVisible()
  expect(srv.appels.filter((a) => a.methode === 'POST' && a.chemin.startsWith('/questions/')).at(-1)?.corps).toEqual({ category: 'logement', scope: 'operation' })
  await expect(page.getByText('Novembre 2026 est à jour.', { exact: false })).toBeVisible()
  await page.locator('.tir-fini').getByRole('link', { name: 'Voir mon mois' }).click()
  await expect(page.getByRole('link', { name: /à classer/ })).toHaveCount(0)
  expect(srv.questions()).toBe(0)
})

test('évolution et paiements réguliers', async ({ page }) => {
  await simulerTirelire(page, {}, serveurTirelire(true))
  await telephone(page)
  await page.goto('/#/tirelire')
  await (await menu(page)).getByRole('link', { name: 'Évolution' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Évolution' })).toBeVisible()
  const barres = page.getByRole('region', { name: 'Dépenses par période' }).locator('button.tir-barre')
  await expect(barres).toHaveCount(12)
  await expect(barres.last()).toHaveAttribute('aria-pressed', 'true')
  await expect(page.getByText(/^Moyenne sur \d+ mois/)).toBeVisible()
  await page.getByRole('button', { name: 'Mois précédent' }).click()
  await expect(barres.nth(10)).toHaveAttribute('aria-pressed', 'true')
  await page.getByRole('button', { name: 'Mois suivant' }).click()
  await expect(barres.last()).toHaveAttribute('aria-pressed', 'true')
  await barres.nth(3).click()
  await expect(barres.nth(3)).toHaveAttribute('aria-pressed', 'true')
  await expect(page.locator('.tir-graphe-tete')).toContainText('Mars 2026')
  await expect(page.getByRole('heading', { name: 'Ce qui a le plus bougé sur l’année' })).toBeVisible()
  await expect(page.locator('.tir-mouvements')).toContainText('Restaurants')
  await page.getByRole('link', { name: 'Voir mars 2026' }).click()
  await expect(page).toHaveURL(/#\/tirelire\/mois\/2026-03-01$/)
  await expect(page.getByRole('heading', { level: 1, name: 'Mars 2026' })).toBeVisible()

  await (await menu(page)).getByRole('link', { name: 'Réguliers' }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Paiements réguliers' })).toBeVisible()
  await expect(page.locator('.tir-intro')).toContainText('dont 63 € d’abonnements')
  await expect(page.locator('.tir-intro')).toContainText('7 paiements réguliers, soit')
  const mensuels = page.getByRole('list', { name: 'Chaque mois' }).getByRole('listitem')
  await expect(mensuels).toHaveCount(5)
  await expect(mensuels.first()).toContainText('Logis Breton')
  await expect(mensuels.first()).toContainText('Logement · prochain le 5 déc.')
  await expect(page.getByRole('list', { name: 'Chaque année' }).getByRole('listitem').first()).toContainText('51 € / mois')
})

test('réglage des périodes : jour fixe', async ({ page }) => {
  const srv = await simulerTirelire(page, {}, serveurTirelire(true))
  await page.goto('/#/tirelire')
  await page.getByRole('link', { name: 'Changer' }).click()
  await expect(page).toHaveURL(/#\/tirelire\/reglages$/)
  await expect(page.getByRole('radio', { name: /Le 1er du mois/ })).toBeChecked()
  await page.getByRole('radio', { name: /Un jour fixe/ }).check()
  await page.getByLabel('Jour de début').selectOption('5')
  await page.getByRole('button', { name: 'Enregistrer' }).click()
  await expect(page.getByRole('status').filter({ hasText: 'Réglage enregistré.' })).toBeVisible()
  await expect(page.getByRole('link', { name: 'Voir mon mois' })).toBeVisible()
  expect(srv.reglage).toEqual({ period: 'jour', start_day: 5 })
  await page.goto('/#/tirelire')
  await expect(page.getByRole('heading', { level: 1, name: '5 novembre – 4 décembre 2026' })).toBeVisible()
  await expect(page.getByText('Périodes : du 5 de chaque mois', { exact: false })).toBeVisible()
})

test('recherche une dépense, l’ouvre avec Entrée et la reclasse', async ({ page }) => {
  const srv = await simulerTirelire(page, {}, serveurTirelire(true))
  await page.goto('/#/tirelire')
  const champ = page.getByLabel('Rechercher une dépense')
  await champ.fill('garage')
  await expect(page).toHaveURL(/#\/tirelire\?q=garage$/)
  await expect(page.getByRole('status').filter({ hasText: '12 résultats' })).toBeVisible()
  await champ.press('Enter')
  await page.getByRole('group', { name: 'Nouvelle catégorie' }).getByRole('button', { name: 'Divers' }).click()
  await expect(page.getByRole('region', { name: 'Dépenses trouvées' })).toContainText('classée par toi')
  expect(srv.appels.find((a) => a.methode === 'PUT' && a.chemin.endsWith('/category'))?.corps).toEqual({ category: 'divers', scope: 'operation' })
})

test('suppression d’un relevé après confirmation', async ({ page }) => {
  const srv = await simulerTirelire(page, {}, serveurTirelire(true))
  await page.goto('/#/tirelire/import')
  const releves = page.getByRole('region', { name: 'Relevés importés' })
  await expect(releves.getByRole('listitem')).toHaveCount(12)
  await page.getByRole('button', { name: 'Supprimer le relevé n° 10 de 2026' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Annuler' }).click()
  expect(srv.releves).toHaveLength(12)
  await page.getByRole('button', { name: 'Supprimer le relevé n° 10 de 2026' }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Supprimer' }).click()
  await expect(releves.getByRole('listitem')).toHaveCount(11)
  expect(srv.appels.some((a) => a.methode === 'DELETE' && a.chemin === '/statements/110')).toBe(true)
})

const ECRANS: [string, string, string][] = [
  ['accueil', '/#/tirelire', 'Dépenses par catégorie'], ['questions', '/#/tirelire/questions', 'Dépense à classer'], ['categorie', '/#/tirelire/categorie/courses?periode=2026-11-01', 'Opérations'],
  ['evolution', '/#/tirelire/evolution', 'Dépenses par période'], ['abonnements', '/#/tirelire/abonnements', 'Paiements réguliers'], ['import', '/#/tirelire/import', 'Relevés importés'], ['reglages', '/#/tirelire/reglages', 'Une période commence'],
]
const pret = async (page: Page, attente: string) => {
  await expect(page.getByRole('region', { name: attente }).or(page.getByRole('group', { name: attente }))).toBeVisible()
  const avis = page.locator('.plbls-toast button')
  if (await avis.count()) await avis.first().click()
  await page.waitForFunction(() => document.getAnimations().every((a) => a.playState !== 'running'))
}

test('téléphone de 390 px : rien ne déborde, onglets dans le menu ; grand écran : onglets dans le panneau', async ({ page }) => {
  await simulerTirelire(page, {}, serveurTirelire(true))
  await telephone(page)
  for (const [nom, chemin, attente] of ECRANS) {
    await page.goto(chemin)
    await pret(page, attente)
    const deborde = await page.evaluate(() => [...document.querySelectorAll('.tir *')].filter((e) => { const r = e.getBoundingClientRect(); return r.width > 0 && (r.right > innerWidth + 0.5 || r.left < -0.5) }).map((e) => e.className).concat(document.documentElement.scrollWidth > innerWidth ? ['page'] : []))
    expect(deborde, nom).toEqual([])
    const petites = await page.evaluate(() => [...document.querySelectorAll('.tir a, .tir button, .tir label')].filter((e) => { const r = e.getBoundingClientRect(); return r.width > 0 && r.height > 0 && r.height < 43.5 && !e.closest('.tir-q-grands') }).map((e) => `${e.tagName} ${e.textContent?.trim().slice(0, 30)}`))
    expect(petites, nom).toEqual([])
  }
  await expect(page.getByRole('navigation', { name: 'Onglets' })).toBeVisible()
  await expect((await menu(page)).getByRole('link', { name: 'Évolution' })).toBeVisible()
  await page.setViewportSize({ width: 1280, height: 900 })
  await page.goto('/#/tirelire')
  await expect(page.getByRole('navigation', { name: 'Onglets' })).toBeHidden()
  await expect(page.getByRole('navigation', { name: 'Tirelire', exact: true }).getByRole('link', { name: 'Évolution' })).toBeVisible()
})

test('accessibilité : aucune violation axe, en clair et en sombre', async ({ page }) => {
  const { default: AxeBuilder } = await import('@axe-core/playwright')
  await simulerTirelire(page, {}, serveurTirelire(true))
  await telephone(page)
  for (const schema of ['light', 'dark'] as const) {
    await page.emulateMedia({ colorScheme: schema })
    for (const [nom, chemin, attente] of ECRANS) {
      await page.goto(chemin)
      await pret(page, attente)
      const res = await new AxeBuilder({ page }).include('#main').exclude('.conn-banner').withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']).analyze()
      expect(res.violations.map((v) => `${schema} ${nom} · ${v.id} : ${v.nodes.map((n) => n.target.join(' ')).join(', ')}`)).toEqual([])
    }
  }
})

test('captures des écrans, téléphone, clair et sombre', async ({ browser }) => {
  const dossier = process.env.TIRELIRE_CAPTURES
  test.skip(!dossier, 'TIRELIRE_CAPTURES=<dossier> pour enregistrer les captures')
  test.setTimeout(240_000)
  for (const schema of ['light', 'dark'] as const) {
    const contexte = await browser.newContext({ viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, colorScheme: schema, locale: 'fr-FR', timezoneId: 'Europe/Paris', serviceWorkers: 'block', baseURL: 'http://localhost:4179' })
    const page = await contexte.newPage()
    const srv = await simulerTirelire(page, {}, serveurTirelire(true))
    for (const [nom, chemin, attente] of ECRANS) {
      await page.goto(chemin)
      await pret(page, attente)
      await page.screenshot({ path: `${dossier}/${nom}-${schema === 'light' ? 'clair' : 'sombre'}.png` })
      if (nom === 'accueil') {
        await tableau(page).getByRole('link', { name: /^Courses/ }).hover()
        await page.waitForFunction(() => document.getAnimations().every((a) => a.playState !== 'running'))
        await page.screenshot({ path: `${dossier}/accueil-categorie-${schema === 'light' ? 'clair' : 'sombre'}.png` })
      }
      if (nom === 'categorie') {
        await page.getByRole('button', { name: /Marché Colline/ }).first().click()
        await page.screenshot({ path: `${dossier}/categorie-reclasser-${schema === 'light' ? 'clair' : 'sombre'}.png` })
      }
    }
    await page.goto('/#/tirelire/import')
    await releve(page).setInputFiles([pdf('releve-2026-11.pdf'), pdf('releve-2026-08-refus.pdf')])
    await expect(page.getByRole('heading', { name: '2 fichiers traités' })).toBeVisible()
    await page.screenshot({ path: `${dossier}/import-resultats-${schema === 'light' ? 'clair' : 'sombre'}.png`, fullPage: true })
    srv.banque.liaisons = [{
      id: 7, bank: 'Crédit Mutuel de Bretagne', country: 'FR', valid_until: '2027-05-30T00:00:00Z', state: 'active', synced_at: '2026-12-01T08:00:00Z', error: null, created_at: '2026-12-01T07:59:00Z',
      accounts: [{ id: 1, iban: 'FR7612345678901234567890123', name: 'Compte courant', synced_from: '2025-01-01', synced_through: '2026-12-01', operations: 42 }],
    }]
    await page.reload()
    await expect(page.getByRole('list', { name: 'Banques reliées' })).toBeVisible()
    await page.getByRole('button', { name: 'Relier une autre banque' }).click()
    await expect(page.getByRole('list', { name: 'Banques disponibles' })).toBeVisible()
    await page.screenshot({ path: `${dossier}/import-banque-${schema === 'light' ? 'clair' : 'sombre'}.png` })
    srv.banque.liaisons = []
    if (schema === 'light') {
      await page.setViewportSize({ width: 1280, height: 860 })
      await page.goto('/#/tirelire')
      await pret(page, 'Dépenses par catégorie')
      await page.screenshot({ path: `${dossier}/accueil-grand-ecran-clair.png` })
    }
    await contexte.close()
  }
})

test('banque : liaison, retour de la banque, synchronisation et suppression', async ({ page }) => {
  const srv = await simulerTirelire(page, {}, serveurTirelire(true))
  await telephone(page)
  await page.route('http://banque.test/**', (route) => route.fulfill({ status: 200, contentType: 'text/html', body: '<h1>Banque</h1>' }))
  await page.goto('/#/tirelire/import')
  const banque = page.getByRole('region', { name: 'Banque' })
  await expect(banque.getByRole('heading', { name: 'Ajoute tes dépenses' })).toBeVisible()
  await banque.getByRole('button', { name: 'Relier ma banque' }).click()
  await expect(banque.getByLabel('Ta banque')).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(banque.getByRole('list', { name: 'Banques disponibles' })).toHaveCount(0)
  await expect(banque.getByRole('button', { name: 'Relier ma banque' })).toBeFocused()
  await page.keyboard.press('Enter')
  await banque.getByLabel('Ta banque').fill('credit')
  await expect(banque.getByRole('list', { name: 'Banques disponibles' }).getByRole('listitem')).toHaveCount(1)
  await banque.getByRole('button', { name: 'Crédit Mutuel de Bretagne' }).click()
  await expect(page).toHaveURL('http://banque.test/auth?banque=Cr%C3%A9dit%20Mutuel%20de%20Bretagne')
  expect(srv.appels.find((a) => a.chemin === '/bank/links' && a.methode === 'POST')?.corps).toEqual({ bank: 'Crédit Mutuel de Bretagne' })

  srv.banque.liaisons = [{
    id: 7, bank: 'Crédit Mutuel de Bretagne', country: 'FR', valid_until: '2027-05-30T00:00:00Z', state: 'active', synced_at: '2026-12-01T08:00:00Z', error: null, created_at: '2026-12-01T07:59:00Z',
    accounts: [{ id: 1, iban: 'FR7612345678901234567890123', name: 'Compte courant', synced_from: '2025-01-01', synced_through: '2026-12-01', operations: 42 }],
  }]
  srv.banque.ajout = 3
  await page.goto('/#/tirelire/import?banque=liee')
  await expect(banque.getByRole('status').first()).toContainText('Banque reliée')
  await expect(page).toHaveURL(/#\/tirelire\/import$/)
  const liees = banque.getByRole('list', { name: 'Banques reliées' })
  await expect(liees).toContainText('Active')
  await expect(liees).toContainText('FR76 •••• 0123 · 42 opérations')
  await banque.getByRole('button', { name: 'Mettre à jour' }).click()
  await expect(banque.getByText('3 opérations ajoutées')).toBeVisible()
  expect(srv.appels.some((a) => a.chemin === '/bank/links/7/sync' && a.methode === 'POST')).toBe(true)

  srv.banque.liaisons[0].state = 'expiree'
  await page.reload()
  await expect(liees).toContainText('Accès expiré')
  await expect(banque.getByRole('button', { name: 'Reconnecter' })).toBeVisible()
  await page.goto('/#/tirelire')
  await expect(page.getByText('Ta banque n’est plus lue depuis le')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Reconnecter' })).toBeVisible()
  await page.goto('/#/tirelire/import')
  await banque.getByRole('button', { name: 'Délier Crédit Mutuel de Bretagne' }).click()
  await page.getByRole('button', { name: 'Délier', exact: true }).click()
  await expect(liees).toHaveCount(0)
  expect(srv.banque.liaisons).toEqual([])
})

test('banque non configurée : pas de section', async ({ page }) => {
  const srv = serveurTirelire()
  srv.banque.enabled = false
  await simulerTirelire(page, {}, srv)
  await page.goto('/#/tirelire/import')
  await expect(page.getByRole('region', { name: 'Dépôt de fichiers' })).toBeVisible()
  await expect(page.getByText('Aucun relevé importé pour l’instant.')).toBeVisible()
  await expect(page.getByRole('region', { name: 'Banque' })).toHaveCount(0)
})
