import { svelte } from '@sveltejs/vite-plugin-svelte'
import { fileURLToPath } from 'node:url'
import { VitePWA } from 'vite-plugin-pwa'
import { defineConfig } from 'vite'
import { appVersion, guillemetsInsecables } from './vite.config'

const dir = (p: string) => fileURLToPath(new URL(p, import.meta.url))

export default defineConfig({
  root: dir('solo/pellicule'),
  base: '/pellicule/',
  envDir: dir('.'),
  plugins: [
    guillemetsInsecables,
    svelte({ configFile: dir('svelte.config.js') }),
    VitePWA({
      registerType: 'autoUpdate',
      manifest: {
        id: '/pellicule/',
        name: 'Pellicule',
        short_name: 'Pellicule',
        description: 'Tes photos et tes vidéos',
        lang: 'fr',
        start_url: '/pellicule/',
        scope: '/pellicule/',
        display: 'standalone',
        background_color: '#f7f3ee',
        theme_color: '#f7f3ee',
        icons: [
          { src: 'icon.svg', sizes: 'any', type: 'image/svg+xml', purpose: 'any' },
          { src: 'icon-maskable.svg', sizes: 'any', type: 'image/svg+xml', purpose: 'maskable' },
        ],
      },
      workbox: {
        globPatterns: ['**/*.{js,css,svg,woff2}'],
        navigateFallback: null,
        runtimeCaching: [{
          urlPattern: ({ request, url }) => url.pathname === '/config.js' || request.mode === 'navigate',
          handler: 'NetworkFirst',
          options: { cacheName: 'pellicule-pages', networkTimeoutSeconds: 5 },
        }],
      },
    }),
  ],
  define: { __APP_VERSION__: JSON.stringify(appVersion) },
  build: { target: 'es2022', emptyOutDir: true, assetsInlineLimit: (fichier) => (fichier.endsWith('.woff2') ? false : undefined) },
  resolve: { conditions: ['browser'], alias: { '@platform': dir('solo/plateforme.ts') }, dedupe: ['svelte'] },
  server: { fs: { allow: [dir('../..')] } },
})
