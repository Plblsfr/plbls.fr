import { expect, test, type Page } from '@playwright/test'
import { activate, composer, creerServeur, userContext, vc } from './outils'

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

test('les soundboards se coupent pour soi depuis le menu « Sons »', async () => {
  await p.evaluate(() => {
    const w = window as unknown as { joues: number }
    w.joues = 0
    const jouer = HTMLAudioElement.prototype.play
    HTMLAudioElement.prototype.play = function () { if (this.src.startsWith('blob:')) w.joues++; return jouer.call(this) }
  })
  const joues = () => p.evaluate(() => (window as unknown as { joues: number }).joues)
  await p.getByRole('button', { name: 'Paramètres du serveur' }).click()
  await p.getByRole('button', { name: 'Sons', exact: true }).first().click()
  const wav = Buffer.alloc(44 + 4800)
  wav.write('RIFF', 0); wav.writeUInt32LE(36 + 4800, 4); wav.write('WAVEfmt ', 8); wav.writeUInt32LE(16, 16); wav.writeUInt16LE(1, 20); wav.writeUInt16LE(1, 22)
  wav.writeUInt32LE(24000, 24); wav.writeUInt32LE(48000, 28); wav.writeUInt16LE(2, 32); wav.writeUInt16LE(16, 34); wav.write('data', 36); wav.writeUInt32LE(4800, 40)
  await p.locator('.sb input[type="file"]').setInputFiles({ name: 'klaxon.wav', mimeType: 'audio/wav', buffer: wav })
  await p.locator('.sb').getByRole('button', { name: 'Ajouter', exact: true }).click()
  await expect(p.locator('.sb-row')).toHaveCount(1)
  await p.keyboard.press('Escape')
  await p.getByRole('link', { name: /^vocal \d/ }).click()

  const sons = vc(p).getByRole('button', { name: /^Sons/ })
  const jouer = async () => {
    const envoi = p.waitForResponse((r) => r.request().method() === 'POST' && r.url().includes('/sounds/'))
    await sons.click()
    await p.getByRole('menuitem', { name: 'klaxon' }).click()
    expect((await envoi).status()).toBe(204)
  }
  await jouer()
  await expect.poll(joues).toBe(1)
  await sons.click()
  await p.getByRole('menuitem', { name: 'Couper les soundboards' }).click()
  await expect(sons).toHaveAccessibleName('Sons (soundboards coupés)')
  await jouer()
  await p.waitForTimeout(1000)
  expect(await joues()).toBe(1)
  await sons.click()
  await p.getByRole('menuitem', { name: 'Réactiver les soundboards' }).click()
  await jouer()
  await expect.poll(joues).toBe(2)
})
