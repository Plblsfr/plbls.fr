import { readFileSync } from 'node:fs'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vitest/config'

const plbls = Object.fromEntries(readFileSync('../../plbls.env', 'utf8').split('\n').map((l) => /^([A-Z0-9_]+)=(.*)$/.exec(l.trim())).filter((m) => m !== null).map((m) => [m[1], m[2]]))
const estompe = (plbls.QUAI_ALLOWED_ORIGINS ?? '').split(',').map((o: string) => o.trim()).find((o: string) => o.startsWith('https://') && !o.includes('tauri.localhost')) ?? ''
const quai = 'http://127.0.0.1:7420'

export default defineConfig({
  base: '/console/',
  plugins: [svelte()],
  define: { __ESTOMPE_URL__: JSON.stringify(estompe) },
  build: { target: 'es2022', sourcemap: false, outDir: 'dist', assetsDir: 'assets', assetsInlineLimit: 0, cssCodeSplit: false, emptyOutDir: true },
  server: { fs: { allow: ['../..'] }, proxy: { '^/console/status$': quai, '^/(?!console)': quai } },
  test: { environment: 'jsdom', include: ['src/**/*.test.ts'], css: false },
  resolve: { conditions: ['browser'], dedupe: ['svelte'] },
})
