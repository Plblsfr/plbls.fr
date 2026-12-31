import { expect, test, type Page } from '@playwright/test'
import { activate, composer, creerServeur, rejoindre, say, userContext } from './outils'

let a: Page
let b: Page

test.beforeAll(async ({ browser }) => {
  a = await (await userContext(browser, 'nina')).newPage()
  b = await (await userContext(browser, 'oscar')).newPage()
  await activate(a, 'nina')
  await activate(b, 'oscar')
  await creerServeur(a, 'Blocage')
  await rejoindre(a, b)
})

test('signaler un message l’envoie à Tanière avec son motif', async () => {
  let recu: Record<string, unknown> = {}
  await a.route('**/api/signalements', (r) => { recu = r.request().postDataJSON(); return r.fulfill({ status: 201, json: { id: 's1', status: 'new' } }) })
  await say(b, 'message à signaler')
  const message = a.locator('.msg').filter({ hasText: 'message à signaler' })
  await message.hover()
  await message.getByRole('button', { name: "Plus d'actions" }).click()
  await a.getByRole('menuitem', { name: 'Signaler ce message' }).click()
  const fenetre = a.getByRole('dialog', { name: 'Signaler un message de oscar' })
  await expect(fenetre.getByRole('button', { name: 'Envoyer' })).toBeDisabled()
  await fenetre.getByRole('button', { name: 'Arnaque ou spam' }).click()
  await a.screenshot({ path: test.info().outputPath('signaler.png') })
  await fenetre.getByRole('button', { name: 'Envoyer' }).click()
  await expect(fenetre).toHaveCount(0)
  expect(recu).toMatchObject({ category: 'personne', title: 'Message de oscar : Arnaque ou spam' })
  expect(recu.description).toContain('message à signaler')
  await a.unroute('**/api/signalements')
})

test('bloquer une personne cache ses messages et coupe les messages privés, débloquer les rend', async () => {
  await say(b, 'message gênant')
  const message = a.locator('.msg').filter({ hasText: 'message gênant' })
  await message.hover()
  await message.getByRole('button', { name: "Plus d'actions" }).click()
  await a.screenshot({ path: test.info().outputPath('menu.png') })
  await a.getByRole('menuitem', { name: 'Bloquer oscar' }).click()
  await a.getByRole('alertdialog').getByRole('button', { name: 'Bloquer' }).click()
  await expect(message).toHaveCount(0)
  await expect(a.getByText('Message d’une personne bloquée').last()).toBeVisible()
  await a.screenshot({ path: test.info().outputPath('cache.png') })
  await a.getByRole('button', { name: 'Afficher', exact: true }).last().click()
  await expect(message).toBeVisible()

  await say(a, 'réponse de nina')
  await b.getByRole('button', { name: 'Profil de nina' }).first().click()
  await b.getByRole('button', { name: 'Envoyer un message' }).click()
  await expect(b.getByText(/tu ne peux pas écrire à cette personne/i)).toBeVisible()

  await a.goto('/#/parametres/account')
  await a.getByRole('heading', { name: 'Personnes bloquées' }).scrollIntoViewIfNeeded()
  await a.screenshot({ path: test.info().outputPath('parametres.png') })
  await a.getByRole('button', { name: 'Débloquer oscar' }).click()
  await expect(a.getByText('Personne. Tu peux bloquer')).toBeVisible()
  await b.keyboard.press('Escape')
  await b.getByRole('button', { name: 'Profil de nina' }).first().click()
  await b.getByRole('button', { name: 'Envoyer un message' }).click()
  await expect(composer(b)).toBeVisible()
  await say(b, 'bonjour en privé')
  await expect(b.locator('.msg').filter({ hasText: 'bonjour en privé' })).toBeVisible()
})
