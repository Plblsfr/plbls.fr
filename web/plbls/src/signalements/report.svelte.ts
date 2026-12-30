import { config } from '../../../socle/lib/config'
import { platform } from '../../../socle/lib/platform'
import { notify } from '../../../socle/lib/ui'

/** `shot` : capture de la fenêtre prise avant l'ouverture du formulaire (app Windows et Android), pour qu'il n'y figure pas. */
export const reportNav = $state<{ open: boolean; shot: Blob | null; envois: number }>({ open: false, shot: null, envois: 0 })

export interface Shot { blob: Blob; name: string; url: string }
export const images = $state<{ liste: Shot[] }>({ liste: [] })

export async function openReport() {
  if (!config.taniereApiUrl) return notify.fail('Les signalements ne sont pas ouverts ici.')
  reportNav.shot = platform.screenshot?.auto ? await platform.screenshot.capture().catch(() => null) : null
  reportNav.open = true
}
