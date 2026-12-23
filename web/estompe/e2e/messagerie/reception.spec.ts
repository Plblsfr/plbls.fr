import { expect, test, type Page } from '@playwright/test'
import { activate, creerServeur, rejoindre, say, userContext } from './outils'

const LISTE = /\/channels\/[^/]+\/messages(\?|$)/

test('un message reçu pendant le chargement du salon s\'affiche sans recharger', async ({ browser }) => {
  const hote: Page = await (await userContext(browser, 'denis')).newPage()
  const invite: Page = await (await userContext(browser, 'elise')).newPage()
  await activate(hote, 'denis')
  await creerServeur(hote, 'Réceptions')
  await activate(invite, 'elise')
  await rejoindre(hote, invite)
  await say(hote, 'avant le chargement')
  await expect(invite.locator('.msg-body').filter({ hasText: 'avant le chargement' })).toBeVisible()

  let liberer = () => {}
  const attente = new Promise<void>((r) => (liberer = r))
  let lue = () => {}
  const pageLue = new Promise<void>((r) => (lue = r))
  await invite.route(LISTE, async (route) => {
    if (route.request().method() !== 'GET') return route.continue()
    const reponse = await route.fetch()
    lue()
    await attente
    await route.fulfill({ response: reponse })
  })
  const temps = invite.waitForEvent('websocket')
  await invite.reload()
  const recu = (await temps).waitForEvent('framereceived', (f) => String(f.payload).includes('pendant le chargement'))
  await pageLue
  await expect(hote.getByRole('region', { name: 'Membres' }).getByTitle('Actions pour elise').getByRole('img', { name: 'En ligne' })).toBeVisible()
  await say(hote, 'pendant le chargement')
  await recu
  liberer()
  await expect(invite.locator('.msg-body')).toHaveText(['avant le chargement', 'pendant le chargement'])
})
