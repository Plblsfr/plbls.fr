/** Raccourci global du push-to-talk (app Windows) : la touche reste active quand une autre fenêtre a le focus. */
import type { GlobalPttDriver } from '../../../../web/estompe/src/lib/platform'
import { touchesLisibles } from '../../../../web/estompe/src/lib/touches'

const refus = $state<Record<string, string>>({})
export const refusDe = (code: string) => refus[code] ?? ''

const failure = (code: string) => `${touchesLisibles(code)} est déjà pris par un autre logiciel. Choisis une autre touche.`

/** Enregistre `code` (KeyboardEvent.code) ; `onChange(true)` à l'appui, `onChange(false)` au relâchement. Renvoie la fonction qui le libère. */
export async function registerGlobalPtt(code: string, onChange: (on: boolean) => void): Promise<() => Promise<void>> {
  const { register, unregister } = await import('@tauri-apps/plugin-global-shortcut')
  try {
    await register(code, (e) => onChange(e.state === 'Pressed'))
    delete refus[code]
  } catch {
    refus[code] = failure(code)
    throw new Error(refus[code])
  }
  return () => unregister(code).catch(() => {})
}

/** Vérifie qu'une touche peut devenir un raccourci global (message d'erreur, ou '' si elle convient). */
export async function checkGlobalPtt(code: string): Promise<string> {
  try {
    await (await registerGlobalPtt(code, () => {}))()
    return ''
  } catch (e) {
    return (e as Error).message
  }
}

export const globalPtt: GlobalPttDriver = { register: registerGlobalPtt, check: checkGlobalPtt, refus: refusDe }
