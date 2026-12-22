import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  plugins: [svelte()],
  resolve: { conditions: ['browser'] },
  build: { target: 'es2022', assetsInlineLimit: 0 },
  server: { fs: { allow: ['../..'] }, proxy: { '/api': 'http://127.0.0.1:8101' } },
  test: { include: ['src/**/*.test.ts'] },
})
