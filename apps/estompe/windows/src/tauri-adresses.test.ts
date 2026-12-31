// @ts-expect-error pas de @types/node dans le projet : le test tourne sous Node via vitest
import { readFileSync } from 'node:fs'
import { expect, it } from 'vitest'
import { adresses, adressesDe, appliquer, CONFS, lireEnv } from '../../../../scripts/estompe/tauri-adresses.mjs'

it('tauri.conf.json suit plbls.env (node scripts/estompe/tauri-adresses.mjs --apply)', () => {
  const env = lireEnv(readFileSync('../../plbls.env', 'utf8'))
  for (const f of CONFS) {
    const conf = JSON.parse(readFileSync(`../../${f}`, 'utf8'))
    expect(conf, f).toEqual(appliquer(conf, adressesDe(f, env)))
  }
})

it('Android : aucune adresse d’Entracte, tout serveur en https pour les données et la vidéo seulement', () => {
  const env = { API_URL: 'https://api.exemple.fr/estompe', WEB_PUBLIC_URL: 'https://exemple.fr', ENTRACTE_PUBLIC_URL: 'https://films.exemple.fr/entracte' }
  const regle = (nom: string, f: string) => adressesDe(f, env).csp.split('; ').find((r: string) => r.startsWith(nom))
  expect(regle('media-src', 'apps/estompe/android/x')).toContain(' https: ')
  expect(regle('connect-src', 'apps/estompe/android/x')).toContain(' https: ')
  expect(regle('script-src', 'apps/estompe/android/x')).toBe("script-src 'self' 'wasm-unsafe-eval'")
  expect(adressesDe('apps/estompe/android/x', env).csp).not.toContain('films.exemple.fr')
  expect(regle('connect-src', 'apps/estompe/windows/x')).not.toContain(' https: ')
})

it('CSP réduite aux origines, mises à jour sous l’adresse du web', () => {
  const a = adresses({ API_URL: 'https://api.exemple.fr/estompe', GATEWAY_URL: 'https://api.exemple.fr/security', VOICE_URL: 'wss://voix.exemple.fr', ENTRACTE_PUBLIC_URL: 'https://api.exemple.fr/entracte', WEB_PUBLIC_URL: 'https://exemple.fr', GEOPF_URL: 'https://cartes.exemple.fr' })
  expect(a.misesAJour).toBe('https://exemple.fr/updates/latest.json')
  expect(a.csp).toContain("media-src 'self' blob: asset: http://asset.localhost https://api.exemple.fr;")
  expect(a.csp).toContain('http://asset.localhost https://api.exemple.fr wss://api.exemple.fr https://voix.exemple.fr wss://voix.exemple.fr https://exemple.fr https://cartes.exemple.fr;')
  expect(a.csp).not.toContain('/estompe')
})
