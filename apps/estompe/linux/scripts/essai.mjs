import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { join } from 'node:path'

const linux = join(import.meta.dirname, '..')
const { _electron } = createRequire(join(linux, '../../../web/plbls/package.json'))('@playwright/test')

const app = await _electron.launch({ executablePath: join(linux, 'dist/Plbls.AppImage'), args: ['--use-fake-device-for-media-stream'], env: { ...process.env, APPIMAGE_EXTRACT_AND_RUN: '1' } })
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

await app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0].close())
assert.equal(await app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0].isVisible()), false)
await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('montrer'))
assert.equal(await app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0].isVisible()), true)
await app.close()
console.log('app Linux : démarrage, micro, WebRTC et fenêtre vérifiés')
