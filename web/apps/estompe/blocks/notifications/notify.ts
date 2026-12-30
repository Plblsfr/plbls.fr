import { prefs } from '../../../../socle/lib/prefs.svelte'
import type { ServerNotification } from '../../lib/types'
import { platform } from '../../../../socle/lib/platform'
import { jouerSon } from '../../lib/sons'

let tap: ((n: ServerNotification) => void) | null = null
/** App Windows : l'overlay des messages reçoit les notifications affichées. */
export const tapNotifications = (f: (n: ServerNotification) => void) => { tap = f }

/** Notification décidée par le serveur (réglages, mentions, ne pas déranger) et reçue en direct par l'app ouverte. `icon` : URL de l'icône du serveur concerné. */
export function showNotification(n: ServerNotification, watching: boolean, icon = '') {
  if (watching && document.hasFocus()) return
  tap?.(n)
  if (!n.silent) jouerSon('message')
  if (!prefs.desktopNotifications) return
  const href = n.url.replace(/^\//, '') // « /#/dm/x » → « #/dm/x »
  void platform.notifications.show({ title: n.title, body: n.body, href, conv: n.msg ? (n.conv ?? '') : '', tag: n.tag, icon }).catch((e) => console.warn('notification impossible', e))
}
