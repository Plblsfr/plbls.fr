import type { Platform } from '../../../../web/socle/lib/platform'
import { setupLinks } from '../../crates/core/ts/liens'
import { debugStore, invoke } from '../../crates/core/ts/tauri'
import { auth } from '../../windows/src/auth'
import { capture } from '../../windows/src/capture'
import { enregistrementWindows } from '../../windows/src/enregistrement'
import { globalPtt } from '../../windows/src/ptt-global.svelte'
import { updates } from '../../windows/src/updates'
import UpdateSettings from '../../windows/src/UpdateSettings.svelte'
import { notifications } from './notifications'

const { enregistrer } = enregistrementWindows(invoke, async (nom, rappel) => (await import('@tauri-apps/api/event')).listen(nom, (e) => rappel(e.payload as Parameters<typeof rappel>[0])))

export const platform: Platform = {
  id: () => 'macos',
  updates: {
    ...updates,
    async install(disponible, progression) {
      await updates.install(disponible, progression)
      await invoke('relancer')
      return false
    },
  },
  auth,
  notifications,
  capture: { ...capture, aide: ' Autorise Plbls dans Réglages Système › Confidentialité et sécurité › Enregistrement de l’écran, puis relance l’app.' },
  globalPtt,
  debugStore,
  spaces: [],
  slots: { settingsUpdate: UpdateSettings },
  start: setupLinks,
  windows: {},
  restoresLastView: () => false,
  openFromNotification: () => false,
  cancelNotification() {},
  reportShortcut: true,
  micHelp: ' Autorise-le dans Réglages Système › Confidentialité et sécurité › Microphone.',
  label: () => 'app Mac',
  enregistrement: { telephone: false, selecteur: false, enregistrer: (source, o) => enregistrer(source, { ...o, demander: false, dossier: null }) },
  pttNote: 'La touche fonctionne dans tout macOS, même quand une autre fenêtre a le focus (tant que tu es dans un salon vocal).',
}
