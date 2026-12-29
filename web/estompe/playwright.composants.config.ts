import { defineConfig } from '@playwright/test'

export default defineConfig({
  testDir: './e2e',
  testMatch: 'composants.spec.ts',
  timeout: 60_000,
  workers: 1,
  reporter: [['list']],
  use: {
    baseURL: 'http://localhost:4180', locale: 'fr-FR', serviceWorkers: 'block', trace: 'retain-on-failure',
    launchOptions: process.env.CHROMIUM_PATH ? { executablePath: process.env.CHROMIUM_PATH } : {},
  },
  webServer: {
    command: 'VITE_API_URL=http://estompe.test VITE_GATEWAY_URL=http://gateway.test VITE_TIRELIRE_URL=http://tirelire.test VITE_GRIFFON_URL=http://griffon.test VITE_ESCALE_URL=http://escale.test VITE_PELLICULE_URL=http://pellicule.test npm run build -- --outDir dist/e2e-composants && npx vite preview --outDir dist/e2e-composants --port 4180 --strictPort',
    url: 'http://localhost:4180',
    reuseExistingServer: false,
    timeout: 180_000,
  },
})
