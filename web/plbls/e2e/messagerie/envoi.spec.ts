import { expect, test, type Page } from '@playwright/test'
import { activate, composer, creerServeur, say, userContext } from './outils'

const ENVOI = /\/channels\/[^/]+\/messages$/

test.describe.configure({ mode: 'serial' })

let p: Page

test.beforeAll(async ({ browser }) => {
  p = await (await userContext(browser, 'camille')).newPage()
  await activate(p, 'camille')
  await creerServeur(p, 'Envois')
})

test.afterEach(async () => { await p.unrouteAll({ behavior: 'ignoreErrors' }) })

test('le champ se vide et le message s\'affiche avant la réponse du serveur, dans l\'ordre', async () => {
  let liberer = () => {}
  const attente = new Promise<void>((r) => (liberer = r))
  await p.route(ENVOI, async (route) => {
    if (route.request().method() === 'POST') await attente
    await route.continue()
  })
  await say(p, 'premier envoi')
  await expect(composer(p)).toHaveText('')
  await expect(p.locator('.envoi').filter({ hasText: 'premier envoi' })).toContainText('Envoi…')
  await say(p, 'second envoi')
  await expect(p.locator('.envoi')).toHaveCount(2)
  liberer()
  await expect(p.locator('.envoi')).toHaveCount(0)
  await expect(p.locator('.msg-body')).toHaveText(['premier envoi', 'second envoi'])
})

test('réponse perdue : le message n\'est ni signalé en échec, ni publié deux fois', async () => {
  await p.route(ENVOI, async (route) => {
    if (route.request().method() !== 'POST') return route.continue()
    await route.fetch()
    await route.abort()
  }, { times: 1 })
  await say(p, 'une seule fois')
  await expect(p.locator('.msg:not(.envoi)').filter({ hasText: 'une seule fois' })).toHaveCount(1)
  await expect(p.locator('.envoi')).toHaveCount(0)
  await p.reload()
  await expect(p.locator('.msg-body').filter({ hasText: 'une seule fois' })).toHaveCount(1)
})

test('serveur injoignable : le message reste, même après un rechargement, puis part avec « Réessayer »', async () => {
  await p.route(ENVOI, (route) => (route.request().method() === 'POST' ? route.abort() : route.continue()))
  await say(p, 'pas encore parti')
  const echec = p.locator('.envoi').filter({ hasText: 'pas encore parti' })
  await expect(echec).toContainText('Non envoyé')
  await p.reload()
  await expect(echec).toContainText('Non envoyé')
  await p.unrouteAll()
  await echec.getByRole('button', { name: 'Réessayer' }).click()
  await expect(p.locator('.envoi')).toHaveCount(0)
  await expect(p.locator('.msg-body').filter({ hasText: 'pas encore parti' })).toHaveCount(1)
})
