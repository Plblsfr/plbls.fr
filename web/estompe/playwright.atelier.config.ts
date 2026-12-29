import { defineConfig } from '@playwright/test'

export default defineConfig({
  testDir: './e2e',
  testMatch: 'atelier.spec.ts',
  timeout: 90_000,
  workers: 1,
  reporter: [['list']],
  use: {
    baseURL: 'http://localhost:4181', locale: 'fr-FR', serviceWorkers: 'block', trace: 'retain-on-failure',
    launchOptions: process.env.CHROMIUM_PATH ? { executablePath: process.env.CHROMIUM_PATH } : {},
  },
  webServer: {
    command: 'VITE_API_URL=http://estompe.test VITE_GATEWAY_URL=http://gateway.test VITE_TANIERE_API_URL=http://taniere.test npm run build -- --outDir dist/e2e-atelier && npx vite preview --outDir dist/e2e-atelier --port 4181 --strictPort',
    url: 'http://localhost:4181',
    reuseExistingServer: false,
    timeout: 180_000,
  },
})
