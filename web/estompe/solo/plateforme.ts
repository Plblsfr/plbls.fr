import type { Platform } from '../src/lib/platform'
import { reseauDuNavigateur } from '../src/lib/reseau'
import { isStandalone, ouvrirFichier } from '../plateforme/src/browser'
import { enregistrement } from '../plateforme/src/enregistrement'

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
