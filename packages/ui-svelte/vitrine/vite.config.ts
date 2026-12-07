import { svelte } from '@sveltejs/vite-plugin-svelte'
import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vite'

export default defineConfig({
  root: fileURLToPath(new URL('.', import.meta.url)),
  base: './',
  plugins: [svelte({ configFile: fileURLToPath(new URL('../svelte.config.js', import.meta.url)) })],
  resolve: { conditions: ['browser'] },
  build: { outDir: '../dist/vitrine', emptyOutDir: true, target: 'es2022' },
  server: { port: 4310, fs: { allow: ['../..'] } },
})
