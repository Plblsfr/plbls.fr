import { platform } from '../../../../socle/lib/platform'
import { prefs } from '../../../../socle/lib/prefs.svelte'
import { notify } from '../../../../socle/lib/ui'

/** État réel du push pour l'interface : « on » seulement si l'abonnement existe et que rien ne le bloque. */
export type PushState = 'on' | 'off' | 'unsupported' | 'denied' | 'unavailable'
export const pushState = (o: { supported: boolean; subscribed: boolean; denied: boolean; serverOff: boolean }): PushState =>
  !o.supported ? 'unsupported' : o.denied ? 'denied' : o.serverOff ? 'unavailable' : o.subscribed ? 'on' : 'off'

export const aProposer = () =>
  prefs.desktopNotifications && !prefs.notifAsked && (platform.notifications.needsGesture() || !!platform.notifications.hint?.())

export async function setupNotifications() {
  if (prefs.notifAsked || !prefs.desktopNotifications || aProposer()) return
  if (!['web', 'pwa'].includes(platform.id())) notify.info('Plbls va te demander l\'autorisation d\'afficher les notifications, pour ne pas manquer tes messages.')
  await activerNotifications()
}

export async function activerNotifications(): Promise<boolean> {
  prefs.notifAsked = true
  prefs.save()
  if (!(await platform.notifications.ask().catch(() => false))) {
    prefs.desktopNotifications = false
    prefs.save()
    return false
  }
  const push = platform.notifications.push
  if (push?.supported() && !(await push.enabled())) await push.enable().catch(() => {})
  return true
}

export function reporterNotifications() {
  prefs.notifAsked = true
  if (!prefs.notifReportee) prefs.notifReportee = 'attente'
  prefs.save()
}

export function reproposerNotifications() {
  if (prefs.notifReportee !== 'attente') return
  prefs.notifReportee = 'revenue'
  prefs.notifAsked = false
  prefs.save()
}
