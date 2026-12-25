import { expect, type Browser, type BrowserContext, type Page } from '@playwright/test'
import { E2E } from '../global-setup'

/** Micro et caméra factices injectés dans la page (indépendant des options de lancement du navigateur). */
function fakeMedia() {
  const md = navigator.mediaDevices
  const devices = [
    { deviceId: 'fake-mic', kind: 'audioinput', label: 'Micro factice', groupId: 'g' },
    { deviceId: 'fake-spk', kind: 'audiooutput', label: 'Sortie factice', groupId: 'g' },
    { deviceId: 'fake-cam', kind: 'videoinput', label: 'Caméra factice', groupId: 'g' },
  ]
  md.enumerateDevices = async () => devices as unknown as MediaDeviceInfo[]
  const real = md.getUserMedia.bind(md)
  md.getUserMedia = async (c?: MediaStreamConstraints) => {
    const out = new MediaStream()
    if (c?.audio) {
      const ctx = new AudioContext()
      const osc = ctx.createOscillator()
      osc.type = 'sawtooth'
      osc.frequency.value = 180
      const g = ctx.createGain()
      g.gain.value = 0.2
      const dest = ctx.createMediaStreamDestination()
      osc.connect(g).connect(dest)
      osc.start()
      out.addTrack(dest.stream.getAudioTracks()[0])
    }
    if (c?.video) {
      const cv = document.createElement('canvas')
      cv.width = 1280
      cv.height = 720
      const x = cv.getContext('2d')!
      let t = 0
      setInterval(() => {
        x.fillStyle = '#246'
        x.fillRect(0, 0, cv.width, cv.height)
        x.fillStyle = '#fc0'
        x.fillRect((t += 12) % 1100, 200, 160, 160)
      }, 66)
      out.addTrack(cv.captureStream(15).getVideoTracks()[0])
    }
    return out.getTracks().length ? out : real(c)
  }
  // Le sélecteur d'écran du système n'existe pas en test : getDisplayMedia renvoie une image animée.
  md.getDisplayMedia = () => md.getUserMedia({ video: true })
}

export async function userContext(browser: Browser, name: string): Promise<BrowserContext> {
  const ctx = await browser.newContext({ locale: 'fr-FR', permissions: ['microphone', 'camera'] })
  await ctx.addInitScript(fakeMedia)
  // Le faux gateway lit l'identité dans le cookie de session (la valeur sert d'id et de pseudo).
  await ctx.addCookies([{ name: '__Secure-plbls_sid', value: name, domain: 'localhost', path: '/', secure: true, httpOnly: true, sameSite: 'Lax' }])
  return ctx
}

export async function activate(page: Page, pseudo: string) {
  await page.goto(E2E.app)
  await page.getByLabel('Pseudo').fill(pseudo)
  await page.getByRole('button', { name: 'Activer mon compte' }).click()
  await expect(page.getByRole('navigation', { name: 'Navigation principale' })).toBeVisible()
}

export const vc = (p: Page) => p.getByRole('main').getByRole('group', { name: 'Commandes vocales' })
export const composer = (p: Page) => p.getByRole('textbox', { name: /^(Message à|Écrire)/ })
export async function say(p: Page, text: string) {
  await composer(p).fill(text)
  await composer(p).press('Enter')
}

export async function creerServeur(p: Page, nom: string) {
  await p.getByRole('navigation', { name: 'Navigation principale' }).getByRole('button', { name: 'Créer ou rejoindre un serveur' }).click()
  await p.getByLabel('Créer un serveur').fill(nom)
  await p.getByRole('button', { name: 'Créer', exact: true }).click()
  await p.getByRole('button', { name: 'Plus tard' }).click()
  await expect(p.getByRole('heading', { name: '# général' })).toBeVisible()
}

export async function rejoindre(hote: Page, invite: Page) {
  await hote.getByRole('button', { name: 'Paramètres du serveur' }).click()
  await hote.getByRole('button', { name: /^Invitations/ }).click()
  await hote.getByRole('button', { name: 'Créer un lien' }).click()
  const lien = await hote.locator('plbls-copy-field input').first().inputValue()
  await hote.keyboard.press('Escape')
  await invite.goto(lien)
  await invite.getByRole('main').getByRole('button', { name: /^Rejoindre / }).click()
  await expect(invite.getByRole('heading', { name: '# général' })).toBeVisible()
}
