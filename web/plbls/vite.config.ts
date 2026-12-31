import { defineConfig } from 'vitest/config'
import { build, loadEnv, type Plugin } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import { VitePWA } from 'vite-plugin-pwa'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

// Version de l'app : celle de tauri.conf.json (la CI y écrit celle de .version avant le build).
export const appVersion: string = JSON.parse(readFileSync('../../apps/estompe/windows/src-tauri/tauri.conf.json', 'utf8')).version

// Chaque plateforme (web, windows, macos, linux, android) a son dossier avec son `src/platform.ts` ; le mode de build la choisit (`--mode windows`).
// web : plateforme/ (image nginx) ; windows, macos, linux et android : apps/estompe/<plateforme> (coques Tauri, Electron pour linux).
const native = (mode: string) => ['windows', 'macos', 'linux', 'android'].includes(mode)
const platformOf = (mode: string) => (native(mode) ? `../../apps/estompe/${mode}` : './plateforme')
const dir = (p: string) => fileURLToPath(new URL(p, import.meta.url))

const plblsEnv = Object.fromEntries(readFileSync('../../plbls.env', 'utf8').split('\n').map((l) => /^([A-Z0-9_]+)=(.*)$/.exec(l.trim())).filter((m) => m !== null).map((m) => [m[1], m[2]]))
const VARIABLES_NATIVES = { VITE_API_URL: 'API_URL', VITE_GATEWAY_URL: 'GATEWAY_URL', VITE_KEYCLOAK_ISSUER: 'KEYCLOAK_ISSUER', VITE_ENTRACTE_URL: 'ENTRACTE_PUBLIC_URL', VITE_SABLIER_URL: 'SABLIER_PUBLIC_URL', VITE_TIRELIRE_URL: 'TIRELIRE_PUBLIC_URL', VITE_PELLICULE_URL: 'PELLICULE_PUBLIC_URL', VITE_ESCALE_URL: 'ESCALE_PUBLIC_URL', VITE_TANIERE_URL: 'TANIERE_URL', VITE_TANIERE_API_URL: 'TANIERE_PUBLIC_URL', VITE_WEB_URL: 'WEB_PUBLIC_URL', VITE_GEOPF_URL: 'GEOPF_URL', VITE_FUSEAU: 'FUSEAU', VITE_CAPTURES_MAX: 'TANIERE_CAPTURES_MAX' }
const nativeEnv = (mode: string) => {
  if (!native(mode)) return {}
  const env = loadEnv(mode, process.cwd(), 'VITE_')
  const valeurs = Object.fromEntries(Object.entries(VARIABLES_NATIVES).map(([vite, cle]) => [vite, env[vite] || plblsEnv[cle] || '']))
  if (mode === 'android') Object.assign(valeurs, { VITE_ENTRACTE_URL: '', VITE_ENTRACTE_LIBRE: 'oui' })
  return Object.fromEntries(Object.entries(valeurs).map(([k, v]) => [`import.meta.env.${k}`, JSON.stringify(v)]))
}

export const guillemetsInsecables: Plugin = {
  name: 'guillemets-insecables',
  apply: 'build',
  enforce: 'pre',
  transform: (code, id) => (/\.(svelte|ts)$/.test(id) ? { code: code.replaceAll('« ', '«\u00a0').replaceAll(' »', '\u00a0»'), map: null } : null),
}

const atelier = (mode: string): Plugin => {
  let sortie = ''
  return {
    name: 'atelier',
    apply: 'build',
    configResolved: (c) => { sortie = resolve(c.root, c.build.outDir) },
    closeBundle: {
      order: 'post',
      sequential: true,
      async handler() {
        if (native(mode) || /e2e-(?!atelier)/.test(sortie)) return
        const { construireAtelier } = await import('./atelier/construire.mjs')
        await construireAtelier(sortie)
      },
    },
  }
}

const solo = (mode: string): Plugin => {
  let sortie = ''
  return {
    name: 'solo',
    apply: 'build',
    configResolved: (c) => { sortie = resolve(c.root, c.build.outDir) },
    closeBundle: {
      order: 'post',
      sequential: true,
      async handler() {
        if (native(mode) || /e2e-/.test(sortie)) return
        await build({ configFile: dir('vite.solo.config.ts'), build: { outDir: resolve(sortie, 'solo/pellicule') } })
      },
    },
  }
}

export default defineConfig(({ mode }) => ({
  plugins: [
    guillemetsInsecables,
    svelte(),
    VitePWA({
      registerType: 'autoUpdate',
      injectRegister: native(mode) ? false : 'auto',
      selfDestroying: native(mode),
      manifest: {
        name: 'Plbls',
        short_name: 'Plbls',
        description: 'Messagerie écrite et vocale',
        lang: 'fr',
        start_url: '/',
        display: 'standalone',
        background_color: '#f7f3ee',
        theme_color: '#f7f3ee',
        icons: [
          { src: 'icon.svg', sizes: 'any', type: 'image/svg+xml', purpose: 'any' },
          { src: 'icon-maskable.svg', sizes: 'any', type: 'image/svg+xml', purpose: 'maskable' },
        ],
        shortcuts: [{ name: 'Pellicule', short_name: 'Pellicule', url: '/#/pellicule', icons: [{ src: 'raccourci-pellicule.png', sizes: '192x192', type: 'image/png' }] }],
      },
      workbox: {
        importScripts: ['push-sw.js'],
        globPatterns: ['**/*.{js,css,svg,woff2}'],
        globIgnores: ['config.js', 'atelier/**', 'solo/**'],
        cleanupOutdatedCaches: false,
        navigateFallback: null,
        runtimeCaching: [{
          urlPattern: ({ request, url }) => url.pathname === '/config.js' || (request.mode === 'navigate' && !/^\/(api|updates)\//.test(url.pathname)),
          handler: 'NetworkFirst',
          options: { cacheName: 'estompe-pages', networkTimeoutSeconds: 5 },
        }],
      },
    }),
    atelier(mode),
    solo(mode),
  ],
  define: { __APP_VERSION__: JSON.stringify(appVersion), ...nativeEnv(mode) },
  build: { target: 'es2022', sourcemap: false, assetsInlineLimit: (fichier) => (fichier.endsWith('.woff2') ? false : undefined) },
  test: {
    environment: 'jsdom',
    setupFiles: ['./src/test-setup.ts'],
    include: ['src/**/*.test.ts', '../socle/**/*.test.ts', '../apps/**/*.test.ts', 'atelier/**/*.test.ts', 'plateforme/src/**/*.test.ts', '../../apps/estompe/windows/src/**/*.test.ts', '../../apps/estompe/macos/src/**/*.test.ts', '../../apps/estompe/linux/src/**/*.test.ts', '../../apps/estompe/android/src/**/*.test.ts', '../../apps/estompe/crates/core/ts/**/*.test.ts'],
    env: { VITE_GATEWAY_URL: 'https://api.exemple.fr/security', VITE_GEOPF_URL: 'https://cartes.exemple.fr', VITE_FUSEAU: 'Europe/Paris', VITE_CAPTURES_MAX: '5' },
    css: false,
    testTimeout: 20000, // runners CI lents : le 1er rendu à froid dépasse 5 s
  },
  resolve: {
    conditions: ['browser'],
    alias: { '@platform': dir(`${platformOf(mode)}/src/platform.ts`) },
    // le socle, les applications et le code natif vivent hors de web/plbls/ : leurs dépendances se résolvent depuis le node_modules du workspace
    dedupe: ['svelte', '@tauri-apps/api', '@tauri-apps/plugin-opener', '@tauri-apps/plugin-notification', '@tauri-apps/plugin-updater', '@tauri-apps/plugin-global-shortcut'],
  },
  server: { fs: { allow: ['../..'] } },
}))
