import type { Platform } from '../../../../web/socle/lib/platform'
import { setupLinks } from '../../crates/core/ts/liens'
import { invoke } from '../../crates/core/ts/tauri'
import { auth } from '../../windows/src/auth'
import { enregistrementWindows } from '../../windows/src/enregistrement'
import UpdateSettings from '../../windows/src/UpdateSettings.svelte'
import Barre from './Barre.svelte'
import { capture } from './capture'
import { notifications } from './notifications'
import { ecouter } from './pont'
import { updates } from './updates'

const { enregistrer } = enregistrementWindows(invoke, async (nom, rappel) => ecouter(nom, rappel))

export const platform: Platform = {
  id: () => 'linux',
  updates,
  auth,
  notifications,
  capture,
  chrome: Barre,
  spaces: [],
  slots: { settingsUpdate: UpdateSettings },
  start: setupLinks,
  windows: {},
  restoresLastView: () => false,
  openFromNotification: () => false,
  cancelNotification() {},
  reportShortcut: true,
  micHelp: ' Vérifie l’entrée choisie dans les réglages de son de ton système.',
  label: () => 'app Linux',
  enregistrement: { telephone: false, selecteur: false, enregistrer },
  pttNote: 'La touche fonctionne quand la fenêtre de Plbls est devant.',
}
