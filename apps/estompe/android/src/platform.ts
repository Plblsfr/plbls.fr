/** App Android (Tauri mobile) : connexion par schéma d'URL, notifications et push FCM, mise à jour par APK, mode conduite. */
import type { Platform } from '../../../../web/estompe/src/lib/platform'
import { reseauDuNavigateur } from '../../../../web/estompe/src/lib/reseau'
import { debugStore } from '../../crates/core/ts/tauri'
import { iaTauri } from '../../crates/core/ts/ia'
import { ESPACE_IA } from '../../../../web/estompe/src/sections/ia/ia'
import IaNav from '../../../../web/estompe/src/sections/ia/IaNav.svelte'
import IaPage from '../../../../web/estompe/src/sections/ia/IaPage.svelte'
import { auth } from './auth'
import { nativeBridge, nativeSession } from './bridge'
import { dicteeAndroid, type PontDictee } from './dictee'
import { castAndroid } from './diffusion'
import { openFromNotification, setupLinks } from './links'
import { notifications } from './notifications'
import SettingsDrive from './SettingsDrive.svelte'
import { setupBgAudio } from './bgaudio.svelte'
import SettingsBgAudio from './SettingsBgAudio.svelte'
import { setupPip } from './pip.svelte'
import SettingsPlayer from './SettingsPlayer.svelte'
import { setupRetour } from './retour'
import { enregistrement } from './telechargements'
import { updates } from './updates'
import { setupVoiceCall, voiceCall } from './voicecall'

export const platform: Platform = {
  id: () => 'android',
  updates,
  auth,
  notifications,
  debugStore,
  screenshot: {
    auto: true,
    async capture() {
      const b64 = (await nativeSession()?.({ op: 'screenshot' }))?.image
      return b64 ? new Blob([Uint8Array.from(atob(b64), (c) => c.charCodeAt(0))], { type: 'image/jpeg' }) : null
    },
  },
  spaces: [{ id: ESPACE_IA, title: 'IA locale', icon: 'etincelle', visible: () => true, nav: IaNav, page: IaPage }],
  ia: iaTauri(false),
  slots: { get settingsNotifications() { return nativeBridge()?.driveSettings ? SettingsDrive : undefined }, get settingsVoice() { return nativeBridge()?.pipState ? SettingsPlayer : undefined }, get settingsDebug() { return nativeBridge()?.bgAudioUpdate ? SettingsBgAudio : undefined } },
  voiceCall,
  enregistrement,
  cast: castAndroid,
  start() { setupLinks(); setupVoiceCall(); setupPip(); setupBgAudio(); setupRetour() },
  windows: {},
  restoresLastView: () => true,
  openFromNotification,
  cancelNotification: (conv) => nativeBridge()?.cancelConv(conv),
  network: reseauDuNavigateur,
  reportShortcut: false,
  micHelp: " Autorisez-le dans les réglages d'Android › Applications › Estompe › Autorisations.",
  label: () => 'app Android',
  dictee: dicteeAndroid(() => { const b = nativeBridge(); return b?.dicteeDisponible ? (b as PontDictee) : undefined }),
  pttNote: "La touche ne fonctionne que lorsque l'onglet Estompe est actif et qu'aucun champ de saisie n'a le focus. Pour parler depuis un jeu ou une autre fenêtre, utilise l'application PC.",
}
