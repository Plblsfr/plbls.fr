import { messageErreur, type NotificationsQuai } from '@plbls/quai-ui'
import { toast } from '../vendor/plbls-ui/plbls-ui.esm.min.js'

const DUREE = 5000

export const notifications: NotificationsQuai = {
  ok: (m) => void toast.show(m, 'succes', DUREE),
  info: (m) => void toast.show(m, 'info', DUREE),
  error: (e, defaut) => void toast.show(messageErreur(e, defaut), 'erreur', DUREE),
  fail: (m) => void toast.show(m, 'erreur', DUREE),
}
