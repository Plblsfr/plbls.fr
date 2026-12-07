import { afterEach, describe, expect, it, vi } from 'vitest'

const ecoute = vi.hoisted(() => ({ rappel: null as ((p: { canGoBack: boolean }) => void) | null }))
vi.mock('@tauri-apps/api/app', () => ({
  onBackButtonPress: (f: (p: { canGoBack: boolean }) => void) => {
    ecoute.rappel = f
    return Promise.resolve({ unregister: async () => {} })
  },
}))

import { router } from '../../../../web/estompe/src/lib/route.svelte'
import { setupRetour } from './retour'

describe('setupRetour', () => {
  afterEach(() => {
    delete (window as unknown as { EstompeNative?: unknown }).EstompeNative
    router.remplacer('#/')
  })

  it("met l'app en arrière-plan seulement depuis l'accueil, sans historique", () => {
    const arrierePlan = vi.fn()
    ;(window as unknown as { EstompeNative: unknown }).EstompeNative = { arrierePlan }
    setupRetour()
    router.remplacer('#/dm/42')
    ecoute.rappel!({ canGoBack: false })
    expect(router.current.name).toBe('home')
    expect(arrierePlan).not.toHaveBeenCalled()
    ecoute.rappel!({ canGoBack: false })
    expect(arrierePlan).toHaveBeenCalledOnce()
  })
})
