import { platform } from '../../lib/platform'

/** `shot` : capture de la fenêtre prise avant l'ouverture du formulaire (app Windows et Android), pour qu'il n'y figure pas. */
export const reportNav = $state<{ open: boolean; shot: Blob | null; envois: number }>({ open: false, shot: null, envois: 0 })

export interface Shot { blob: Blob; name: string; url: string; id?: string }
export const images = $state<{ liste: Shot[] }>({ liste: [] })

export async function openReport() {
  reportNav.shot = platform.screenshot?.auto ? await platform.screenshot.capture().catch(() => null) : null
  reportNav.open = true
}
