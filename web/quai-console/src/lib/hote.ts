import { installerHoteQuai, messageErreur, type HoteQuai } from '@plbls/quai-ui'
import Chargement from '../composants/Chargement.svelte'
import Fenetre from '../composants/Fenetre.svelte'
import Icone from '../composants/Icone.svelte'
import { confirmer } from './confirmation.svelte'
import { notifications } from './notifications'
import { routeur } from './routeur.svelte'
import type { SessionConsole } from './session.svelte'

export const PERMISSIONS_CONSOLE = { read: true, operate: true, admin: true } as const

export function hoteConsole(session: SessionConsole): HoteQuai {
  return {
    client: session.client,
    notifications,
    confirmer,
    messageErreur,
    navigation: { lien: (section, id) => routeur.lien(section, id), aller: (href) => routeur.aller(href) },
    composants: { Icone, Chargement, Fenetre },
  }
}

export const installerHoteConsole = (session: SessionConsole) => installerHoteQuai(hoteConsole(session))
