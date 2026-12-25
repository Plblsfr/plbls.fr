/** App Windows (Tauri) : connexion par serveur loopback, toasts, mise à jour par le plugin updater, partage natif, overlays. */
import type { Platform } from '../../../../web/estompe/src/lib/platform'
import { prefs } from '../../../../web/estompe/src/lib/prefs.svelte'
import { debugStore, invoke } from '../../crates/core/ts/tauri'
import { iaTauri } from '../../crates/core/ts/ia'
import { ESPACE_IA } from '../../../../web/estompe/src/sections/ia/ia'
import { ia } from '../../../../web/estompe/src/sections/ia/ia.svelte'
import IaNav from '../../../../web/estompe/src/sections/ia/IaNav.svelte'
import IaPage from '../../../../web/estompe/src/sections/ia/IaPage.svelte'
import { contenusIa, pagesIa } from '../../../../web/estompe/src/sections/ia/recherche'
import { auth } from './auth'
import { dicteeWindows } from './dictee'
import { enregistrementWindows } from './enregistrement'
import { capture, captureSelf } from './capture'
import { startMsgOverlay } from './msg-overlay.svelte'
import MsgOverlay from './MsgOverlay.svelte'
import { notifications } from './notifications'
import Overlay from './Overlay.svelte'
import { overlayUi, startOverlay, toggleOverlay } from './overlay.svelte'
import { demarrerMontage } from './montage.svelte'
import FenetreBarre from './FenetreBarre.svelte'
import { remplacerMenusNatifs } from './menus'
import { globalPtt } from './ptt-global.svelte'
import { ESPACE } from './replay'
import { startReplayOverlay } from './replay-overlay.svelte'
import { contenusClips, demarrerReplay, pagesClips, replay } from './replay.svelte'
import ReplayGalerie from './ReplayGalerie.svelte'
import ReplayNav from './ReplayNav.svelte'
import ReplayOverlay from './ReplayOverlay.svelte'
import SettingsMesures from './SettingsMesures.svelte'
import SettingsOverlay from './SettingsOverlay.svelte'
import SettingsShare from './SettingsShare.svelte'
import UpdateSettings from './UpdateSettings.svelte'
import { updates } from './updates'

export const platform: Platform = {
  id: () => 'windows',
  updates,
  auth,
  notifications,
  capture,
  globalPtt,
  chrome: FenetreBarre,
  debugStore,
  screenshot: { auto: true, capture: captureSelf },
  spaces: [{ id: ESPACE, title: 'Clips', icon: 'clips', visible: () => replay.present, nav: ReplayNav, page: ReplayGalerie, pages: pagesClips, contenus: contenusClips },
    { id: ESPACE_IA, title: 'IA locale', icon: 'ia', visible: () => true, pastille: () => (ia.nouveau ? 'Du nouveau dans l’IA locale' : ''), nav: IaNav, page: IaPage, pages: pagesIa, contenus: contenusIa }],
  ia: iaTauri(true),
  slots: { settingsIndex: { voice: ['Overlay natif', "Masquer le contenu des messages dans l'overlay", 'Afficher le jeu en cours aux autres'], debug: ['Mesures de performance', "Options d'économie de mémoire de WebView2"] }, settingsUpdate: UpdateSettings, settingsPtt: SettingsOverlay, settingsShare: SettingsShare, settingsDebug: SettingsMesures },
  installer() { remplacerMenusNatifs() },
  start() {
    startOverlay() // overlay des participants du salon vocal
    startMsgOverlay() // messages privés et mentions sur le jeu
    void demarrerReplay().then(demarrerMontage)
    startReplayOverlay()
  },
  windows: { '#overlay': Overlay, '#msg-overlay': MsgOverlay, '#replay-overlay': ReplayOverlay },
  restoresLastView: () => false,
  openFromNotification: () => false,
  cancelNotification() {},
  reportShortcut: true,
  toH264: async (file) => new Blob([await invoke<ArrayBuffer>('video_to_h264', new Uint8Array(await file.arrayBuffer()))], { type: 'video/mp4' }),
  async foregroundApp() { return (await invoke<{ name: string | null }>('foreground_info')).name },
  micHelp: ' Autorise-le dans Paramètres Windows › Confidentialité et sécurité › Microphone (applications de bureau).',
  label: () => 'app Windows',
  dictee: dicteeWindows((cmd, args) => invoke(cmd, args), async (nom, rappel) => (await import('@tauri-apps/api/event')).listen(nom, (e) => rappel(e.payload as Parameters<typeof rappel>[0]))),
  enregistrement: enregistrementWindows(invoke, async (nom, rappel) => (await import('@tauri-apps/api/event')).listen(nom, (e) => rappel(e.payload as Parameters<typeof rappel>[0]))),
  pttNote: 'La touche fonctionne dans tout Windows, même quand une autre fenêtre a le focus (tant que tu es dans un salon vocal).',
  voiceOverlay: { available: () => prefs.overlayWhen !== 'never', hidden: () => overlayUi.hidden, toggle: toggleOverlay },
}
