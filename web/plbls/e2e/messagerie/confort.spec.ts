import { expect, test, type Page } from '@playwright/test'
import { activate, composer, creerServeur, say, userContext, vc } from './outils'

test.describe.configure({ mode: 'serial' })

let p: Page

test.beforeAll(async ({ browser }) => {
  p = await (await userContext(browser, 'gael')).newPage()
  await activate(p, 'gael')
  await creerServeur(p, 'Confort')
})

test('une pièce jointe refusée se renvoie sans la choisir à nouveau, et n\'arrête pas les autres', async () => {
  await p.route(/\/files$/, (r) => (r.request().postData()?.includes('casse.txt') ? r.fulfill({ status: 503, json: { error: { code: 'x', message: '' } } }) : r.continue()))
  await p.locator('input[type=file]').first().setInputFiles([{ name: 'casse.txt', mimeType: 'text/plain', buffer: Buffer.from('un') }, { name: 'bon.txt', mimeType: 'text/plain', buffer: Buffer.from('deux') }])
  const reessayer = p.getByRole('button', { name: 'Réessayer l\'envoi de casse.txt' })
  await expect(reessayer).toBeVisible()
  await expect(p.locator('.pending .file-chip').filter({ hasText: 'bon.txt' })).toContainText('4 o')
  const refusEcrit = p.getByRole('alert').filter({ hasText: 'casse.txt' })
  await expect(refusEcrit).toContainText('Le fichier n’est pas parti.')
  const avis = await refusEcrit.boundingBox()
  const champ = await composer(p).boundingBox()
  expect(avis!.y + avis!.height).toBeLessThanOrEqual(champ!.y)
  await p.screenshot({ path: test.info().outputPath('piece-jointe.png') })
  await p.unroute(/\/files$/)
  await reessayer.click()
  await expect(reessayer).toHaveCount(0)
  await p.getByRole('button', { name: 'Envoyer', exact: true }).click()
  await expect(p.locator('.msg').filter({ hasText: 'casse.txt' })).toContainText('bon.txt')
})

test('une citation suit la modification puis la suppression du message d\'origine', async () => {
  await say(p, 'texte de départ')
  const origine = p.locator('.msg:not(.envoi)').filter({ hasText: 'texte de départ' }).first()
  await origine.hover()
  await origine.getByRole('button', { name: 'Répondre' }).click()
  await say(p, 'ma réponse')
  await expect(p.locator('.reply-ref')).toContainText('texte de départ')
  await origine.hover()
  await origine.getByRole('button', { name: 'Modifier' }).click()
  await p.getByLabel('Modifier le message').fill('texte corrigé')
  await p.getByLabel('Modifier le message').press('Enter')
  await expect(p.locator('.reply-ref')).toContainText('texte corrigé')
  const corrige = p.locator('.msg').filter({ hasText: 'texte corrigé' }).first()
  await corrige.hover()
  await corrige.getByRole('button', { name: 'Supprimer' }).click()
  await p.getByRole('alertdialog').getByRole('button', { name: 'Supprimer' }).click()
  await expect(p.locator('.reply-ref')).toHaveCount(0)
})

test('dans son salon vocal, les commandes ne sont affichées qu\'une fois', async () => {
  await p.getByRole('link', { name: 'vocal', exact: true }).click()
  await p.getByRole('button', { name: 'Rejoindre le salon' }).click()
  await expect(vc(p)).toBeVisible()
  const commandes = p.getByRole('group', { name: 'Commandes vocales' })
  await expect(commandes).toHaveCount(1)
  await p.screenshot({ path: test.info().outputPath('vocal.png') })
  await p.getByRole('link', { name: 'général' }).click()
  await expect(commandes).toHaveCount(1)
  await expect(vc(p)).toHaveCount(0)
})
