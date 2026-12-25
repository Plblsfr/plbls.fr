import type { MenuItem } from '@plbls/ui-svelte'
import { app } from './store.svelte'
import { notify } from './ui'
import type { ConvKey, NotifyLevel } from './types'

const NIVEAUX: [NotifyLevel, string][] = [['all', 'Tous les messages'], ['mentions', 'Mentions seulement'], ['none', 'Rien']]

export function niveauNotifs(key: ConvKey): NotifyLevel {
  const { levels } = app.notifySettings
  const id = key.slice(2)
  if (key.startsWith('d:')) return (levels[id] ?? 'all') === 'all' ? 'all' : 'none'
  return levels[id] ?? levels[app.channel(id)?.server.id ?? ''] ?? 'mentions'
}

async function regler(key: ConvKey, niveau: NotifyLevel) {
  if (!app.notifyLus) await app.loadNotifySettings()
  await app.saveNotifySettings({ levels: { ...app.notifySettings.levels, [key.slice(2)]: niveau } })
}

export const choixNotifs = (key: ConvKey): MenuItem[] =>
  NIVEAUX.filter(([n]) => n !== 'mentions' || key.startsWith('c:')).map(([n, label]) => ({
    label,
    checked: niveauNotifs(key) === n,
    run: () => void regler(key, n).catch((e) => notify.error(e, 'Le réglage n’a pas pu être enregistré')),
  }))

export const entreeNotifs = (key: ConvKey): MenuItem[] => [{ label: 'Notifications', suite: () => choixNotifs(key) }]
