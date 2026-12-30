import type { MenuItem } from '@plbls/ui-svelte'
import { app } from './store.svelte'
import { notify } from '../../../socle/lib/ui'
import type { ConvKey, NotifyLevel } from './types'

type Niveau = [NotifyLevel | '', string]
const NIVEAUX: Niveau[] = [['all', 'Tous les messages'], ['mentions', 'Mentions seulement'], ['none', 'Rien']]

export function niveauNotifs(key: ConvKey): NotifyLevel {
  const { levels } = app.notifySettings
  const id = key.slice(2)
  if (key.startsWith('d:')) return (levels[id] ?? 'all') === 'all' ? 'all' : 'none'
  return levels[id] ?? levels[app.channel(id)?.server.id ?? ''] ?? 'mentions'
}

export async function reglerNiveau(id: string, niveau: NotifyLevel | ''): Promise<boolean> {
  try {
    if (!app.notifyLus) await app.loadNotifySettings()
    const levels = { ...app.notifySettings.levels }
    if (niveau) levels[id] = niveau
    else delete levels[id]
    await app.saveNotifySettings({ levels })
    return true
  } catch (e) {
    notify.error(e, 'Ce réglage n’a pas pu être enregistré')
    return false
  }
}

const choix = (id: string, nom: string, actuel: string, niveaux: Niveau[]): MenuItem[] =>
  niveaux.map(([n, label]) => ({
    label,
    checked: actuel === n,
    run: () => void reglerNiveau(id, n).then((ok) => { if (ok) notify.ok(`Notifications de « ${nom} » : ${label.toLowerCase()}.`) }),
  }))

export const choixNotifsServeur = (id: string, nom: string): MenuItem[] => choix(id, nom, app.notifySettings.levels[id] ?? 'mentions', NIVEAUX)

export function choixNotifs(key: ConvKey): MenuItem[] {
  const id = key.slice(2)
  if (key.startsWith('d:')) return choix(id, app.nomDm(id) ?? 'cette conversation', niveauNotifs(key), NIVEAUX.filter(([n]) => n !== 'mentions'))
  return choix(id, app.channel(id)?.channel.name ?? 'ce salon', app.notifySettings.levels[id] ?? '', [['', 'Comme le serveur'], ...NIVEAUX])
}

export const entreeNotifs = (key: ConvKey): MenuItem[] => [{ label: 'Notifications', suite: () => choixNotifs(key) }]
