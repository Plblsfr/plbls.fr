import { svelte } from '@sveltejs/vite-plugin-svelte'
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import type { Plugin } from 'vite'
import { defineConfig } from 'vitest/config'

const dir = (p: string) => fileURLToPath(new URL(p, import.meta.url))
const version = JSON.parse(readFileSync('../../.version', 'utf8')).taniere ?? '0.0.0'

const guillemetsInsecables: Plugin = {
  name: 'guillemets-insecables',
  apply: 'build',
  enforce: 'pre',
  transform: (code, id) => (/\.(svelte|ts)$/.test(id) ? { code: code.replaceAll('« ', '«\u00a0').replaceAll(' »', '\u00a0»'), map: null } : null),
}

export default defineConfig({
  plugins: [guillemetsInsecables, svelte()],
  define: { __APP_VERSION__: JSON.stringify(version) },
  resolve: { conditions: ['browser'], alias: { $plbls: dir('../estompe/src'), '@platform': dir('../estompe/plateforme/src/platform.ts') }, dedupe: ['svelte'] },
  build: { target: 'es2022', assetsInlineLimit: 0 },
  server: { fs: { allow: ['../..'] }, proxy: { '/api': 'http://127.0.0.1:8104' } },
  test: { environment: 'jsdom', setupFiles: ['./src/test-setup.ts'], include: ['src/**/*.test.ts'], css: false, testTimeout: 20000 },
})
