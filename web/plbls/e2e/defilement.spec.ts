import { resolve } from 'node:path'
import { expect, test, type Page, type Route } from '@playwright/test'

const ORIGINE = 'http://localhost:4179'
const ESTOMPE = 'http://estompe.test'
const cors = { 'access-control-allow-origin': ORIGINE, 'access-control-allow-credentials': 'true', 'access-control-allow-headers': '*', 'access-control-allow-methods': '*' }
const json = (route: Route, body: unknown) => route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(body), headers: cors })
const serveur = { id: 's1', name: 'Amis', owner_id: 'me', icon_version: 0 }
const personnes = [{ id: 'me', pseudo: 'moi' }, { id: 'u2', pseudo: 'camille' }, { id: 'u3', pseudo: 'dominique' }]
const debut = Date.parse('2026-01-01T08:00:00Z')
const messages = Array.from({ length: 1500 }, (_, i) => {
  const lignes = (i * 7919) % 5 === 0 ? 6 : (i * 104729) % 3 === 0 ? 3 : 1
  return {
    id: String(1000 + i), channel_id: 'c1', author: personnes[(i * 31) % 3 === 0 ? 0 : i % 7 < 4 ? 1 : 2],
    content: Array.from({ length: lignes }, (_, l) => `Message ${i} ligne ${l} — un peu de texte pour remplir la ligne et forcer un retour.`).join('\n'),
    created_at: new Date(debut + i * 9 * 60_000).toISOString(), edited_at: null, attachments: [], reactions: [], mentions: [],
    ...(i === 1499 ? { reply_to: { id: '2400', author: personnes[1], content: 'Message 1400 ligne 0' } } : {}),
  }
})

async function salon(page: Page, ancrageNatif: boolean, telephone = false) {
  if (!ancrageNatif) await page.addInitScript(() => {
    const supporte = CSS.supports.bind(CSS)
    CSS.supports = ((a: string, b?: string) => (a === 'overflow-anchor' ? false : b === undefined ? supporte(a) : supporte(a, b))) as typeof CSS.supports
  })
  await page.route(`${ESTOMPE}/**`, async (route) => {
    const url = new URL(route.request().url())
    if (route.request().method() === 'OPTIONS') return route.fulfill({ status: 204, headers: cors })
    switch (url.pathname) {
      case '/me': return json(route, { activated: true, allowed: true, admin: false, rights: ['access'], id: 'me', pseudo: 'moi', sub: 'kc-moi', blocks: [] })
      case '/unread': return json(route, { channels: [], dms: [], counts: {} })
      case '/me/notify-settings': return json(route, { levels: {}, types: { dm: true, mention: true, channel: true, voice: true }, preview: true, sound: true })
      case '/avatars': case '/statuses': case '/banners': return json(route, {})
      case '/ws-ticket': return json(route, { ticket: 't' })
      case '/servers': return json(route, [serveur])
      case '/servers/s1': return json(route, { server: serveur, channels: [{ id: 'c1', name: 'général', kind: 'text', position: 0 }], members: personnes.map((p) => ({ ...p, online: true })), roles: [], permissions: ['view_channel', 'send_messages'] })
      case '/channels/c1/messages': {
        if (route.request().method() === 'POST') return json(route, { ...messages[0], id: '9000', author: personnes[0], content: route.request().postDataJSON().content, created_at: new Date().toISOString() })
        const limite = Number(url.searchParams.get('limit') ?? 50)
        const avant = url.searchParams.get('before')
        const apres = url.searchParams.get('after')
        if (apres) {
          const de = messages.findIndex((m) => m.id === apres) + 1
          return json(route, { messages: messages.slice(de, de + limite), has_more: de + limite < messages.length })
        }
        const fin = avant ? messages.findIndex((m) => m.id === avant) : messages.length
        if (avant) await new Promise((r) => setTimeout(r, 250))
        return json(route, { messages: messages.slice(Math.max(0, fin - limite), fin), has_more: fin - limite > 0 })
      }
      default: return json(route, route.request().method() === 'GET' ? [] : {})
    }
  })
  if (!telephone) await page.setViewportSize({ width: 1280, height: 800 })
  await page.goto('/#/s/s1/c1')
  await expect(page.getByText('Message 1499 ligne 0')).toBeVisible()
  if (!telephone) await page.locator('.messages').hover()
}

const etat = (page: Page) => page.evaluate(async () => {
  await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(r, 0))))
  const el = document.querySelector<HTMLElement>('.messages')!
  const haut = el.getBoundingClientRect().top
  const visibles = [...el.querySelectorAll<HTMLElement>('[data-id]')]
    .map((n) => ({ id: n.dataset.id!, y: n.getBoundingClientRect().top - haut, bas: n.getBoundingClientRect().bottom - haut }))
    .filter((r) => r.bas > 0 && r.y < el.clientHeight)
  return { st: el.scrollTop, visibles }
})

for (const ancrageNatif of [true, false]) {
  test(`défilement rapide vers le haut (${ancrageNatif ? 'ancrage du navigateur' : 'ancrage tenu par l’app'}) : chaque cran déplace le texte lu d'exactement un cran, au chargement de l'historique comme au passage en liste fenêtrée`, async ({ page }) => {
    await salon(page, ancrageNatif)
    const sauts: string[] = []
    for (let i = 0; i < 90; i++) {
      const avant = await etat(page)
      await page.mouse.wheel(0, -250)
      await page.waitForFunction(() => !document.querySelector('.thread-more button:disabled'))
      const apres = await etat(page)
      const commun = avant.visibles.find((v) => apres.visibles.some((w) => w.id === v.id))
      if (!commun) { sauts.push(`cran ${i} : plus aucun message commun à l'écran`); continue }
      const deplace = apres.visibles.find((w) => w.id === commun.id)!.y - commun.y
      if (Math.abs(deplace - Math.min(250, avant.st)) > 2) sauts.push(`cran ${i} : le message ${commun.id} bouge de ${Math.round(deplace)} px au lieu de ${Math.round(Math.min(250, avant.st))}`)
    }
    expect(sauts).toEqual([])
  })
}

test('défilement rapide vers le haut : l’historique arrive avant que la liste bute en haut', async ({ page }) => {
  await salon(page, true)
  let butees = 0
  for (let i = 0; i < 100; i++) {
    await page.mouse.wheel(0, -400)
    await page.waitForTimeout(50)
    if (await page.evaluate(() => document.querySelector('.messages')!.scrollTop === 0 && !document.querySelector('.thread-start'))) butees++
  }
  expect(butees).toBe(0)
})

test('rechargée loin dans l’historique, une conversation reprend sur le message lu', async ({ page }) => {
  await salon(page, true)
  for (let i = 0; i < 40; i++) {
    await page.mouse.wheel(0, -400)
    await page.waitForFunction(() => !document.querySelector('.thread-more button:disabled'))
  }
  await page.waitForTimeout(300)
  const lu = (await etat(page)).visibles[0]
  expect(Number(lu.id)).toBeLessThan(2450)
  await page.reload()
  await expect(page.locator(`[data-id="${lu.id}"]`)).toBeVisible()
  await expect.poll(async () => Math.abs(((await etat(page)).visibles.find((v) => v.id === lu.id)?.y ?? 9999) - lu.y)).toBeLessThan(40)
})

test('barre de défilement : tirer le curseur vers le haut après l’avoir tenu un moment éloigne du bas sans y revenir', async ({ page }) => {
  await salon(page, true)
  const liste = page.locator('.messages')
  const { x, y, bas } = await liste.evaluate((el) => {
    const r = el.getBoundingClientRect()
    const curseur = Math.max(el.clientHeight * el.clientHeight / el.scrollHeight, 20)
    return { x: r.left + el.offsetWidth - (el.offsetWidth - el.clientWidth) / 2, y: r.top + el.clientHeight - curseur / 2, bas: el.scrollHeight - el.scrollTop - el.clientHeight }
  })
  expect(bas).toBeLessThan(2)
  await page.mouse.move(x, y)
  await page.mouse.down()
  await page.waitForTimeout(900)
  for (let i = 1; i <= 20; i++) {
    await page.mouse.move(x, y - i * 10)
    await page.waitForTimeout(30)
  }
  const pendant = await liste.evaluate((el) => el.scrollHeight - el.scrollTop - el.clientHeight)
  await page.mouse.up()
  await page.waitForTimeout(300)
  const apres = await liste.evaluate((el) => el.scrollHeight - el.scrollTop - el.clientHeight)
  expect(pendant).toBeGreaterThan(1000)
  expect(apres).toBeGreaterThan(1000)
})

for (const ancrageNatif of [true, false]) {
  test(`reconnexion du temps réel (${ancrageNatif ? 'ancrage du navigateur' : 'ancrage tenu par l’app'}) : le message lu dans l'historique reste à sa place`, async ({ page }) => {
    const sockets: { close: () => Promise<void> }[] = []
    await page.routeWebSocket(/\/ws\?/, (ws) => { sockets.push(ws) })
    await salon(page, ancrageNatif)
    for (let i = 0; i < 30; i++) {
      await page.mouse.wheel(0, -400)
      await page.waitForFunction(() => !document.querySelector('.thread-more button:disabled'))
    }
    await page.waitForTimeout(500)
    const avant = await etat(page)
    const lu = avant.visibles[0]
    expect(Number(lu.id)).toBeLessThan(2450)
    const resync = page.waitForRequest((r) => r.url().includes('/channels/c1/messages') && !r.url().includes('before='))
    await sockets.at(-1)!.close()
    await resync
    await page.waitForTimeout(800)
    const apres = await etat(page)
    const meme = apres.visibles.find((v) => v.id === lu.id)
    expect(meme, `le message ${lu.id} n'est plus à l'écran`).toBeTruthy()
    expect(Math.abs(meme!.y - lu.y)).toBeLessThanOrEqual(2)
  })
}

async function remonter(page: Page, crans: number) {
  for (let i = 0; i < crans; i++) {
    await page.mouse.wheel(0, -400)
    await page.waitForFunction(() => !document.querySelector('.thread-more button:disabled'))
  }
  await page.waitForFunction(() => !document.querySelector('.messages [data-id="2499"]'))
}

const auBas = (page: Page) => page.waitForFunction(() => {
  const el = document.querySelector('.messages')!
  return el.scrollHeight - el.scrollTop - el.clientHeight < 2 && !!el.querySelector('[data-id="2499"]')
})

test('long historique : une citation mène au message cité même s’il n’est plus dessiné', async ({ page }) => {
  await salon(page, true)
  await remonter(page, 40)
  await page.locator('.messages').evaluate((el) => { el.scrollTop = el.scrollHeight })
  await auBas(page)
  expect(await page.locator('.messages [data-id="2400"]').count()).toBe(0)
  await page.locator('.messages [data-id="2499"] .reply-ref').click()
  await expect(page.locator('.messages [data-id="2400"]')).toBeInViewport()
})

test('long historique : envoyer un message ramène au bas', async ({ page }) => {
  await salon(page, true)
  await remonter(page, 40)
  await page.locator('textarea').fill('Me revoilà')
  await page.locator('textarea').press('Enter')
  await expect(page.locator('.messages [data-id="9000"]')).toBeInViewport()
  expect(await page.locator('.messages').evaluate((el) => el.scrollHeight - el.scrollTop - el.clientHeight)).toBeLessThan(2)
})

test('long historique : un bouton ramène aux derniers messages, puis la liste suit de nouveau le bas', async ({ page }) => {
  await salon(page, true)
  await expect(page.getByRole('button', { name: 'Revenir aux derniers messages' })).toHaveCount(0)
  await remonter(page, 40)
  await page.getByRole('button', { name: 'Revenir aux derniers messages' }).click()
  await auBas(page)
  await expect(page.getByRole('button', { name: 'Revenir aux derniers messages' })).toHaveCount(0)
})

test.describe('téléphone', () => {
  test.use({ viewport: { width: 412, height: 800 }, hasTouch: true, isMobile: true })

  const appuiLong = (page: Page) => page.locator('.messages [data-id="2498"] .msg-body').evaluate((el) => {
    const r = el.getBoundingClientRect()
    el.dispatchEvent(new PointerEvent('contextmenu', { bubbles: true, cancelable: true, pointerType: 'touch', clientX: r.left + 20, clientY: r.top + 10 }))
  })

  test('toucher un message ne déplace rien, puis « Répondre » du menu donne la saisie au champ, pour que le clavier s’ouvre', async ({ page }) => {
    await salon(page, true, true)
    const message = page.locator('.messages [data-id="2498"]')
    const avant = await message.boundingBox()
    await message.locator('.msg-body').tap()
    expect(await message.boundingBox()).toEqual(avant)
    await appuiLong(page)
    await page.getByRole('menuitem', { name: 'Répondre' }).tap()
    await expect(page.locator('.reply-bar')).toBeVisible()
    await expect(page.locator('.composer textarea')).toBeFocused()
  })

  test('appui long pendant la saisie : le menu ne retire pas la saisie au champ, le clavier reste ouvert', async ({ page }) => {
    await salon(page, true, true)
    await page.locator('.composer textarea').tap()
    await expect(page.locator('.composer textarea')).toBeFocused()
    await appuiLong(page)
    const repondre = page.getByRole('menuitem', { name: 'Répondre' })
    await expect(repondre).toBeVisible()
    await expect(page.locator('.composer textarea')).toBeFocused()
    await repondre.tap()
    await expect(page.locator('.reply-bar')).toBeVisible()
    await expect(page.locator('.composer textarea')).toBeFocused()
  })

  async function doigt(page: Page) {
    const cdp = await page.context().newCDPSession(page)
    const envoyer = (type: 'touchStart' | 'touchMove' | 'touchEnd', x = 0, y = 0) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: type === 'touchEnd' ? [] : [{ x, y }] })
    return {
      poser: (x: number, y: number) => envoyer('touchStart', x, y),
      lever: () => envoyer('touchEnd'),
      async glisser(de: [number, number], a: [number, number], pas = 10) {
        for (let i = 1; i <= pas; i++) await envoyer('touchMove', de[0] + ((a[0] - de[0]) * i) / pas, de[1] + ((a[1] - de[1]) * i) / pas)
      },
    }
  }
  const bordDroit = (page: Page) => page.locator('.nav-drawer').evaluate((el) => Math.round(el.getBoundingClientRect().right))
  const largeurMenu = (page: Page) => page.locator('.nav-drawer').evaluate((el) => (el as HTMLElement).offsetWidth)

  test('glisser vers la droite déplie le menu sous le doigt, glisser vers la gauche le referme', async ({ page }) => {
    await salon(page, true, true)
    const d = await doigt(page)
    const largeur = await largeurMenu(page)
    expect(await bordDroit(page)).toBe(0)

    await d.poser(60, 400)
    await d.glisser([60, 400], [200, 405])
    const milieu = await bordDroit(page)
    expect(milieu).toBeGreaterThan(90)
    expect(milieu).toBeLessThanOrEqual(140)
    await page.screenshot({ path: test.info().outputPath('menu-en-cours.png') })
    await d.glisser([200, 405], [380, 405])
    await d.lever()
    await expect.poll(() => bordDroit(page)).toBe(largeur)
    await expect(page.locator('.app')).toHaveAttribute('data-nav', 'open')
    await expect(page.locator('.scrim')).toBeVisible()

    await d.poser(350, 400)
    await d.glisser([350, 400], [60, 400])
    await d.lever()
    await expect.poll(() => bordDroit(page)).toBe(0)
    await expect(page.locator('.app')).toHaveAttribute('data-nav', 'closed')
    await expect(page.locator('.scrim')).toBeHidden()
  })

  test('ouvrir le menu ne déplace ni les messages ni le champ de message, la barre du bas monte avec le doigt', async ({ page }) => {
    await salon(page, true, true)
    const places = () => page.evaluate(() => ['.messages', '.composer'].map((s) => document.querySelector(s)!.getBoundingClientRect().toJSON()))
    const hautBarre = () => page.locator('.tabbar').evaluate((el) => el.getBoundingClientRect().top)
    const avant = await places()
    await expect(page.locator('.tabbar')).toBeHidden()
    const d = await doigt(page)
    await d.poser(60, 400)
    await d.glisser([60, 400], [260, 400])
    expect(await hautBarre()).toBeGreaterThan(740)
    expect(await hautBarre()).toBeLessThan(800)
    expect(await places()).toEqual(avant)
    await page.screenshot({ path: test.info().outputPath('en-cours.png') })
    await d.glisser([260, 400], [380, 400])
    await d.lever()
    await expect.poll(hautBarre).toBe(736)
    await expect(page.locator('.tabbar')).toBeVisible()
    expect(await places()).toEqual(avant)
    await page.screenshot({ path: test.info().outputPath('ouvert.png') })
  })

  test('une notification ne bloque pas le toucher sur le menu ouvert', async ({ page }) => {
    await salon(page, true, true)
    await page.getByRole('button', { name: 'Menu', exact: false }).first().tap()
    await expect.poll(() => bordDroit(page)).toBe(await largeurMenu(page))
    await page.evaluate(async (module) => (await import(module)).notify.fail('Exemple de notification'), `/@fs${resolve(import.meta.dirname, '../../socle/lib/ui.ts')}`)
    await expect(page.getByText('Exemple de notification')).toBeVisible()
    expect(await page.evaluate(() => !!document.elementFromPoint(200, 400)?.closest('.nav-drawer'))).toBe(true)
  })

  test('un petit glissement arrêté avant la moitié laisse le menu fermé', async ({ page }) => {
    await salon(page, true, true)
    const d = await doigt(page)
    await d.poser(60, 400)
    await d.glisser([60, 400], [160, 400])
    expect(await bordDroit(page)).toBeGreaterThan(0)
    await page.evaluate(() => new Promise((r) => setTimeout(r, 150)))
    await d.lever()
    await expect.poll(() => bordDroit(page)).toBe(0)
    await expect(page.locator('.app')).toHaveAttribute('data-nav', 'closed')
  })

  test('le menu ne vole pas le défilement : vertical dans les messages, horizontal dans un bloc de code', async ({ page }) => {
    await salon(page, true, true)
    const d = await doigt(page)
    const defilement = () => page.locator('.messages').evaluate((el) => el.scrollTop)
    const avant = await defilement()
    await d.poser(200, 300)
    await d.glisser([200, 300], [230, 500])
    expect(await bordDroit(page)).toBe(0)
    await d.lever()
    await expect.poll(defilement).toBeLessThan(avant)

    await page.locator('.main').evaluate((el) => {
      const code = document.createElement('pre')
      code.id = 'large'
      code.style.cssText = 'position:absolute;z-index:9;left:0;top:300px;width:300px;height:80px;margin:0;overflow-x:auto'
      code.innerHTML = '<div style="width:2000px;height:60px"></div>'
      el.append(code)
      code.scrollLeft = 500
    })
    await d.poser(60, 330)
    await d.glisser([60, 330], [280, 330])
    expect(await bordDroit(page)).toBe(0)
    await d.lever()
    await expect.poll(() => page.locator('#large').evaluate((el) => el.scrollLeft)).toBeLessThan(500)
    await expect(page.locator('.app')).toHaveAttribute('data-nav', 'closed')
  })
})
