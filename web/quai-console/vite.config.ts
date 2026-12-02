import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vitest/config'

const quai = process.env.QUAI_URL || 'http://127.0.0.1:8097'

export default defineConfig({
  base: '/console/',
  plugins: [svelte()],
  build: { target: 'es2022', sourcemap: false, outDir: 'dist', assetsDir: 'assets', assetsInlineLimit: 0, cssCodeSplit: false, emptyOutDir: true },
  server: { fs: { allow: ['../..'] }, proxy: { '^/console/status$': quai, '^/(?!console)': quai } },
  test: { environment: 'jsdom', include: ['src/**/*.test.ts'], css: false },
  resolve: { conditions: ['browser'], dedupe: ['svelte'] },
})
