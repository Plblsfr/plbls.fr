import { expect, test, type Page } from '@playwright/test'
import { activate, composer, creerServeur, userContext } from './outils'

test.describe.configure({ mode: 'serial' })

let p: Page

test.beforeAll(async ({ browser }) => {
  p = await (await userContext(browser, 'fanny')).newPage()
  await activate(p, 'fanny')
  await creerServeur(p, 'Vocaux')
  await p.getByRole('link', { name: 'vocal', exact: true }).click()
  await p.getByRole('button', { name: 'Rejoindre le salon' }).click()
  await expect(p.getByText('Vocal connecté')).toBeVisible()
})

test('la perte du réseau est annoncée tout de suite, sans quitter le salon', async () => {
  await p.context().setOffline(true)
  await expect(p.getByText('Reconnexion…', { exact: true })).toBeVisible()
  await p.context().setOffline(false)
  await expect(p.getByText('Vocal connecté')).toBeVisible()
})

test('push-to-talk : une touche qui n\'écrit rien ouvre le micro depuis le champ de message', async () => {
  await p.getByRole('button', { name: 'Paramètres', exact: true }).click()
  const reglages = p.getByRole('dialog')
  await reglages.getByRole('button', { name: 'Voix et vidéo' }).click()
  await reglages.getByLabel('Réduction de bruit').selectOption('standard')
  await reglages.getByLabel('Activation du micro').selectOption('ptt')
  await reglages.getByRole('button', { name: 'Changer', exact: true }).click()
  await reglages.getByLabel('Touche pour parler : nouvelle touche').press('F8')
  await p.keyboard.press('Escape')
  await p.getByRole('link', { name: 'général' }).click()
  await composer(p).click()
  const parle = p.locator('.me-bar .speaking')
  await expect(parle).toHaveCount(0)
  await p.keyboard.down('F8')
  await expect(parle).toHaveCount(1)
  await p.keyboard.up('F8')
  await expect(parle).toHaveCount(0)
})
