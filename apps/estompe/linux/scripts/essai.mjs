import assert from 'node:assert/strict'
import { execFileSync, spawnSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { createRequire } from 'node:module'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

const linux = join(import.meta.dirname, '..')
const { _electron } = createRequire(join(linux, '../../../web/plbls/package.json'))('@playwright/test')

const maison = mkdtempSync(join(tmpdir(), 'plbls-'))
const env = { ...process.env, XDG_DATA_HOME: join(maison, 'données'), XDG_CONFIG_HOME: join(maison, 'config') }
const installee = join(env.XDG_DATA_HOME, 'plbls/app')
execFileSync(join(linux, 'dist/Plbls.AppImage'), ['--installer'], { env: { ...env, APPIMAGE_EXTRACT_AND_RUN: '1' } })
assert.match(readFileSync(join(env.XDG_DATA_HOME, 'applications/plbls.desktop'), 'utf8'), new RegExp(`^Exec="${installee}/AppRun"$`, 'm'))
assert.match(readFileSync(join(env.XDG_DATA_HOME, 'applications/plbls-partage.desktop'), 'utf8'), new RegExp(`^Exec=${installee}/plbls-partage$`, 'm'))
assert.match(spawnSync(join(installee, 'plbls-partage'), { encoding: 'utf8' }).stderr, /^usage/)

const app = await _electron.launch({ executablePath: join(installee, 'AppRun'), args: ['--use-fake-device-for-media-stream'], env })
const page = await app.firstWindow()
await page.waitForFunction(() => document.querySelector('#app')?.childElementCount)

assert.equal(await page.evaluate(() => location.origin), 'tauri://localhost')
assert.match(await page.evaluate(async () => (await fetch('/')).headers.get('content-security-policy')), /default-src 'self'/)
assert.equal(await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('toString').catch((e) => e)), 'commande refusée : toString')
assert.deepEqual(await page.evaluate(async () => (await navigator.mediaDevices.getUserMedia({ audio: true, video: true })).getTracks().map((t) => t.kind).sort()), ['audio', 'video'])
assert.equal(await page.evaluate(() => new Promise((fini) => {
  const [a, b] = [new RTCPeerConnection(), new RTCPeerConnection()]
  a.onicecandidate = (e) => b.addIceCandidate(e.candidate)
  b.onicecandidate = (e) => a.addIceCandidate(e.candidate)
  a.createDataChannel('essai').onopen = () => fini('ouvert')
  a.setLocalDescription().then(() => b.setRemoteDescription(a.localDescription)).then(() => b.setLocalDescription()).then(() => a.setRemoteDescription(b.localDescription)).catch((e) => fini(String(e)))
})), 'ouvert')

await app.evaluate(async ({ BrowserWindow }) => { const f = new BrowserWindow({ width: 400, height: 300, title: 'Fenêtre partagée' }); await f.loadURL('data:text/html;charset=utf-8,<title>Fenêtre partagée</title><body style="background:red">') })
const sources = await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('capture_sources'))
assert.ok(sources.some((s) => s.kind === 'screen' && s.width > 0), JSON.stringify(sources))
assert.ok(!sources.some((s) => /Plbls$/.test(s.title)), JSON.stringify(sources))
const partagee = sources.find((s) => s.title === 'Fenêtre partagée')
assert.match(await page.evaluate((id) => window.__TAURI_INTERNALS__.invoke('capture_miniature', { id }), partagee.id), /^data:image\/png/)
const partager = (id) => page.evaluate(async (id) => {
  if (id) await window.__TAURI_INTERNALS__.invoke('capture_choisir', { id })
  try {
    const video = Object.assign(document.createElement('video'), { muted: true, srcObject: await navigator.mediaDevices.getDisplayMedia({ video: true }) })
    await video.play()
    const { videoWidth: l, videoHeight: h } = video
    const image = new OffscreenCanvas(l, h).getContext('2d')
    image.drawImage(video, 0, 0)
    video.srcObject.getTracks().forEach((t) => t.stop())
    const coins = [[20, 60], [l - 20, h - 20]].map(([x, y]) => image.getImageData(x, y, 1, 1).data)
    return coins.every(([r, v, b]) => r > 200 && v < 60 && b < 60) ? 'rouge' : `${l} × ${h}, ${coins.map((c) => c.join(' ')).join(' et ')}`
  } catch (e) { return e.name }
}, id)
assert.equal(await partager(partagee.id), 'rouge')
assert.equal(await partager(), 'AbortError')
await app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows().find((f) => f.getTitle() === 'Fenêtre partagée').destroy())

assert.equal(await app.evaluate(({ BrowserWindow }) => { const f = BrowserWindow.getAllWindows()[0]; return f.getSize().join() === f.getContentSize().join() }), true)
await page.getByRole('button', { name: 'Fermer', exact: true }).click()
await app.evaluate(({ BrowserWindow }) => { const f = BrowserWindow.getAllWindows()[0]; return f.isVisible() ? new Promise((ok) => f.once('hide', ok)) : undefined })
await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('montrer'))
assert.equal(await app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0].isVisible()), true)
await app.close()
rmSync(maison, { recursive: true, force: true })
console.log('app Linux : installation, démarrage, micro, WebRTC, partage d’écran et fenêtre vérifiés')
