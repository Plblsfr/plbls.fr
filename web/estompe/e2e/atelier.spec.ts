import { type FrameLocator, expect, type Locator, type Page, type Route, test } from '@playwright/test'
import { PAGES } from '../atelier/pages.js'

type PageCopie = { n: string; h: string; profil?: string; app?: string; scene?: string }

async function simuler(page: Page, baseURL: string, envois: { corps: Record<string, any> | null; images: number }) {
  const cors = { 'access-control-allow-origin': baseURL, 'access-control-allow-credentials': 'true' }
  const json = (route: Route, body: unknown, status = 200) => route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(body), headers: cors })
  await page.route(/^http:\/\/(gateway|estompe|taniere)\.test\//, (route) => {
    const requete = route.request(), chemin = new URL(requete.url()).pathname
    if (requete.method() === 'OPTIONS') return route.fulfill({ status: 204, headers: { ...cors, 'access-control-allow-headers': '*', 'access-control-allow-methods': '*' } })
    if (requete.method() === 'POST' && chemin === '/api/signalements/r/captures') { envois.images++; return route.fulfill({ status: 204, headers: cors }) }
    if (requete.method() === 'POST' && chemin === '/api/signalements') { envois.corps = requete.postDataJSON(); return json(route, { id: 'r', status: 'new' }, 201) }
    switch (chemin) {
      case '/me': return json(route, { activated: true, allowed: true, admin: false, rights: ['access'], capabilities: {}, id: 'me', pseudo: 'moi', sub: 'kc-moi', blocks: [] })
      case '/api/attente/nombre': return json(route, { total: 0 })
      case '/unread': return json(route, { channels: [], dms: [], counts: {} })
      case '/me/notify-settings': return json(route, { levels: {}, types: { dm: true, mention: true, channel: true, voice: true }, preview: true, sound: true })
      case '/avatars': case '/statuses': return json(route, {})
      case '/ws-ticket': return json(route, { ticket: 't' })
      default: return json(route, [])
    }
  })
  await page.addInitScript(() => localStorage.setItem('atelier.vu', '1'))
}

const pret = (outil: FrameLocator | Page) => expect(outil.locator('#attente')).toBeHidden({ timeout: 30_000 })

test('Proposer une modification : l’idée part en signalement, avec l’image d’avant et celle d’après', async ({ page, baseURL }) => {
  const envois = { corps: null as Record<string, any> | null, images: 0 }
  await simuler(page, baseURL!, envois)
  await page.goto('/#/')
  await page.evaluate(() => localStorage.setItem('temoin', 'intact'))
  await page.getByRole('link', { name: /Atelier/ }).first().click()
  const outil = page.frameLocator('iframe[title^="Atelier"]')
  await pret(outil)
  const cles = () => page.evaluate(() => Object.keys(localStorage).filter((k) => !k.startsWith('atelier.')).sort())
  const avant = await cles()
  await outil.getByRole('button', { name: 'Modifier' }).click()
  const calque = outil.frameLocator('#calque')
  await calque.getByRole('heading', { level: 1 }).first().dblclick({ position: { x: 12, y: 10 } })
  await page.keyboard.type('Quoi de neuf ?')
  await page.keyboard.press('Enter')
  await outil.getByRole('button', { name: 'Terminé' }).click()
  await outil.getByLabel('En quelques mots').fill('Un accueil plus simple')
  await outil.getByRole('button', { name: 'Envoyer', exact: true }).click()
  await expect(outil.getByRole('heading', { name: 'Merci, c’est envoyé' })).toBeVisible({ timeout: 40_000 })
  expect(envois.images).toBe(2)
  expect(envois.corps).toMatchObject({ title: 'Un accueil plus simple', category: 'interface', service: 'estompe', tech: { Page: 'Accueil', Adresse: '#/' } })
  expect(envois.corps!.description).toContain('Quoi de neuf ?')
  expect(envois.corps!.logs).toContain('.svelte')
  expect(await cles()).toEqual(avant)
  await outil.getByRole('dialog').getByRole('button').last().click()
  await outil.getByRole('button', { name: 'Quitter l’Atelier' }).click()
  await expect(page).toHaveURL(/#\/$/)
  await expect(page.locator('iframe[title^="Atelier"]')).toHaveCount(0)
})

test('La croix quitte l’Atelier en une fois après s’être promené dans la copie', async ({ page, baseURL }) => {
  await simuler(page, baseURL!, { corps: null, images: 0 })
  await page.goto('/#/')
  await page.evaluate(() => { location.hash = '#/parametres' })
  await page.evaluate(() => { location.hash = '#/atelier' })
  const outil = page.frameLocator('iframe[title^="Atelier"]')
  await pret(outil)
  const copie = outil.frameLocator('#vrai')
  for (const hash of ['#/films', '#/stats', '#/tirelire']) await copie.locator('body').evaluate((_, h) => { const a = document.createElement('a'); a.href = h; document.body.append(a); a.click(); a.remove() }, hash)
  await outil.getByRole('button', { name: 'Quitter l’Atelier' }).dblclick()
  await expect(page.locator('iframe[title^="Atelier"]')).toHaveCount(0)
  await expect(page).toHaveURL(/#\/parametres(\/account)?$/)
})

test('Modifier à la souris : glisser une ligne, poser un titre ailleurs, étirer, déposer un bloc, tout annuler', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('atelier.vu', '1'))
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto('/atelier/')
  await pret(page)
  await page.locator('#modifier').click()
  await expect(page.locator('#cadre')).toHaveClass(/edite/)
  const calque = page.frameLocator('#calque')
  const milieu = async (l: Locator) => { const r = (await l.boundingBox())!; return { x: r.x + r.width / 2, y: r.y + r.height / 2, r } }
  const glisser = async (de: { x: number; y: number }, x: number, y: number) => { await page.mouse.move(de.x, de.y); await page.mouse.down(); await page.mouse.move(x, y, { steps: 12 }); await page.mouse.up() }
  const changements = async () => {
    await page.locator('#modifier').click()
    const l = await page.locator('dialog .liste li').allTextContents()
    await page.locator('dialog [data-fermer]').first().click()
    return l
  }

  const max = await milieu(calque.getByText('Tu peux regarder le budget').first())
  await glisser(await milieu(calque.getByText('J’apporte le petit déjeuner').first()), max.x, max.y + 12)
  expect(await changements()).toEqual([expect.stringMatching(/^Déplacer Ligne « lea-f.* après Ligne « Max/)])

  const { r } = await milieu(calque.getByRole('heading', { name: /Bonjour/ }))
  await glisser({ x: r.x + 15, y: r.y + 20 }, r.x + 90, r.y + 40)
  expect((await changements())[1]).toMatch(/^Déplacer Titre « Bonjour.* vers la droite et .* vers le bas$/)

  await calque.getByRole('button', { name: /Rejoindre « Jeux »/ }).click({ force: true })
  const coin = await milieu(calque.locator('#at-repere > .p[data-p=se]'))
  await glisser(coin, coin.x - 60, coin.y + 20)
  expect((await changements())[2]).toMatch(/^Changer la taille de Bouton/)

  await page.getByRole('button', { name: 'Blocs' }).click()
  const cible = await milieu(calque.getByText('À rattraper').first())
  await page.locator('[data-bloc=alerte]').scrollIntoViewIfNeeded()
  await glisser(await milieu(page.locator('[data-bloc=alerte]')), cible.x, cible.y - 30)
  expect((await changements())[3]).toMatch(/^Ajouter Alerte/)

  for (let i = 0; i < 4; i++) await page.locator('#annuler').click()
  await expect(page.locator('#annuler')).toBeDisabled()
  expect(await changements()).toEqual([])
})

const toutes = PAGES.flatMap((g: { nom: string; pages: PageCopie[] }, i: number) => g.pages.map((p, j) => ({ ...p, groupe: g.nom, i, j })))
const LOTS = 6
for (let lot = 0; lot < LOTS; lot++) {
  test(`Toutes les pages de la copie s’ouvrent et se modifient (${lot + 1}/${LOTS})`, async ({ page }) => {
    test.setTimeout(240_000)
    const ennuis: string[] = []
    let ici = ''
    page.on('pageerror', (e) => ennuis.push(`${ici} : ${e.message}`))
    page.on('console', (m) => { if (/Content Security Policy/.test(m.text())) ennuis.push(`${ici} : ${m.text()}`) })
    await page.route((u) => u.protocol.startsWith('http') && u.hostname !== 'localhost', (r) => { ennuis.push(`${ici} : requête sortante ${r.request().url()}`); return r.abort() })
    await page.addInitScript(() => localStorage.setItem('atelier.vu', '1'))
    await page.goto('/atelier/')
    await pret(page)
    for (const p of toutes.filter((_, n) => n % LOTS === lot)) {
      ici = `${p.groupe}, ${p.n}`
      await page.locator('#pages').click()
      await page.locator(`[data-page="${p.i},${p.j}"]`).click()
      await page.waitForTimeout(p.profil || p.app || p.scene ? 1500 : 500)
      await pret(page)
      await page.locator('#modifier').click()
      await expect(page.locator('#cadre'), ici).toHaveClass(/edite/, { timeout: 15_000 })
      const texte = await page.frameLocator('#calque').locator('body').innerText()
      if (texte.trim().length < 20) ennuis.push(`${ici} : page vide`)
      await page.locator('#modifier').click()
      await page.getByRole('button', { name: 'Quitter sans rien changer' }).click()
    }
    expect(ennuis).toEqual([])
  })
}
