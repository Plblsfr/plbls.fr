import { ApiError } from './api'

export const preuve = $state<{ en: ((faite: boolean) => void) | null }>({ en: null })

function demander(): Promise<boolean> {
  preuve.en?.(false)
  return new Promise((rendre) => {
    preuve.en = (faite) => { preuve.en = null; rendre(faite) }
  })
}

export async function avecPreuve<T>(action: () => Promise<T>): Promise<T> {
  try { return await action() } catch (e) {
    if (!(e instanceof ApiError) || e.code !== 'proof_required' || !(await demander())) throw e
    return action()
  }
}
