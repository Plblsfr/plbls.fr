import { defineConfig, devices } from '@playwright/test'

export default defineConfig({
  testDir: './e2e',
  forbidOnly: !!process.env.CI,
  use: { contextOptions: { reducedMotion: 'reduce' }, baseURL: 'http://127.0.0.1:4320', locale: 'fr-FR', timezoneId: 'Europe/Paris', launchOptions: { executablePath: process.env.CHROMIUM_PATH || undefined } },
  projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'] } }],
  webServer: { command: 'npm run build && npx vite preview --host 127.0.0.1 --port 4320 --strictPort', url: 'http://127.0.0.1:4320', reuseExistingServer: false },
})
