import type { Platform } from '../lib/platform'
import { reseauDuNavigateur } from '../lib/reseau'
import { isStandalone, ouvrirFichier } from '../navigateur/browser'
import { enregistrement } from '../navigateur/enregistrement'

export const platform = {
  id: () => (isStandalone() ? 'pwa' : 'web'),
  label: () => (isStandalone() ? 'PWA' : 'navigateur'),
  spaces: [],
  slots: {},
  windows: {},
  start() { void import('virtual:pwa-register').then((m) => m.registerSW({ immediate: true })) },
  network: reseauDuNavigateur,
  enregistrement,
  ouvrirFichier,
} satisfies Partial<Platform> as unknown as Platform
