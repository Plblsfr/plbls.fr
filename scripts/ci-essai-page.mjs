#!/usr/bin/env node
import { readFileSync } from 'node:fs'
import { chromium, expect } from '@playwright/test'

const [url, reglages] = process.argv.slice(2)
if (!url) throw new Error('usage : ci-essai-page.mjs <url> [script qui écrit la configuration du site]')

const FICHIERS = ['document', 'script', 'stylesheet', 'font', 'image']
const origine = new URL(url).origin
const erreurs = []
const appels = new Set()

const navigateur = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH || undefined })
const page = await navigateur.newPage({ serviceWorkers: 'block' })
page.on('pageerror', (e) => erreurs.push(`erreur JavaScript : ${e.message}`))
page.on('console', (m) => { if (/Content Security Policy/i.test(m.text())) erreurs.push(`bloqué par la CSP : ${m.text()}`) })
page.on('response', (r) => {
  if (r.url().startsWith(origine) && r.status() >= 400 && FICHIERS.includes(r.request().resourceType())) erreurs.push(`${r.status()} sur ${r.url()}`)
})
await page.route((u) => u.origin !== origine, (r) => {
  appels.add(r.request().url())
  if (r.request().isNavigationRequest()) return r.fulfill({ contentType: 'text/html', body: `<script>location.replace(${JSON.stringify(url)})</script>` })
  return r.fulfill({
    status: 401, json: { error: 'unauthorized' },
    headers: { 'access-control-allow-origin': origine, 'access-control-allow-credentials': 'true', 'access-control-allow-headers': '*' },
  })
})

const reponse = await page.goto(url, { waitUntil: 'load' })
await expect(page.locator('#app')).toHaveText(/\S/, { useInnerText: true, timeout: 20_000 }).catch(() => erreurs.push('page vide : rien ne s’affiche dans #app'))
await page.waitForTimeout(2000)

if (reglages) {
  const plbls = Object.fromEntries([...readFileSync('plbls.env', 'utf8').matchAll(/^([A-Z_]+)=(.+)$/gm)].map((m) => [m[1], m[2]]))
  const config = Object.values(await page.evaluate(() => globalThis.__ESTOMPE__ ?? {})).map(String)
  const csp = (reponse.headers()['content-security-policy'] ?? '').split(/[ ;]+/)
  for (const nom of readFileSync(reglages, 'utf8').match(/for cle in (.+); do/)[1].split(' ').filter((n) => !n.startsWith('GATEWAY__'))) {
    if (!plbls[nom]) erreurs.push(`${nom} : absent de plbls.env`)
    else if (!plbls[nom].startsWith('/') && !(plbls[nom].startsWith('ws') ? csp : config).includes(plbls[nom])) erreurs.push(`${nom} : le site n’a pas reçu ${plbls[nom]}`)
  }
  if (![...appels].some((a) => a.startsWith(plbls.GATEWAY_URL) || a.startsWith(plbls.API_URL))) erreurs.push('le site n’appelle ni la connexion ni l’API au démarrage')
}

console.log(`Affiché : ${(await page.locator('body').innerText()).trim().replace(/\s+/g, ' ').slice(0, 200)}`)
console.log(`Appels extérieurs : ${[...appels].join(', ') || 'aucun'}`)
await navigateur.close()
for (const e of new Set(erreurs)) console.error(`::error::${e}`)
if (erreurs.length) process.exit(1)
console.log(`Page ok (${url})`)
