import type { MenuItem } from '@plbls/ui-svelte'
import { app } from '../../lib/store.svelte'
import { notify } from '../../lib/ui'
import type { NotifyLevel } from '../../lib/types'

const NIVEAUX = [['all', 'Tous les messages'], ['mentions', 'Mentions seulement'], ['none', 'Rien']] as const

export function reglerNiveau(id: string, v: string) {
  const levels = { ...app.notifySettings.levels }
  if (v) levels[id] = v as NotifyLevel
  else delete levels[id]
  return app.saveNotifySettings({ levels }).then(() => true, (e) => {
    notify.error(e, 'Ce réglage n’a pas pu être enregistré')
    return false
  })
}

export function choixNiveau(id: string, nom: string, salon = false): MenuItem[] {
  const actuel = app.notifySettings.levels[id] ?? (salon ? '' : 'mentions')
  return [...(salon ? [['', 'Comme le serveur'] as const] : []), ...NIVEAUX].map(([v, label]) => ({
    label,
    checked: actuel === v,
    run: () => void reglerNiveau(id, v).then((ok) => { if (ok) notify.ok(`Notifications de « ${nom} » : ${label.toLowerCase()}.`) }),
  }))
}
