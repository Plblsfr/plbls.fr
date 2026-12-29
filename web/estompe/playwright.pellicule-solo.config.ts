import { defineConfig } from '@playwright/test'

export default defineConfig({
  testDir: './e2e',
  testMatch: 'pellicule-solo.spec.ts',
  timeout: 60_000,
  workers: 1,
  reporter: [['list']],
  use: {
    baseURL: 'http://localhost:4179', locale: 'fr-FR', timezoneId: 'Europe/Paris', colorScheme: 'dark', serviceWorkers: 'block', trace: 'retain-on-failure',
    launchOptions: process.env.CHROMIUM_PATH ? { executablePath: process.env.CHROMIUM_PATH } : {},
  },
  webServer: {
    command: 'VITE_GATEWAY_URL=http://gateway.test VITE_PELLICULE_URL=http://pellicule.test VITE_WEB_URL=http://plbls.test npx vite build --config vite.solo.config.ts --outDir ../../dist/e2e-pellicule-solo && npx vite preview --config vite.solo.config.ts --outDir ../../dist/e2e-pellicule-solo --port 4179 --strictPort',
    url: 'http://localhost:4179',
    reuseExistingServer: false,
    timeout: 180_000,
  },
})
