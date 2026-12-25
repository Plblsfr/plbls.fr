/** App Android (Tauri mobile) : connexion par schéma d'URL, notifications et push FCM, mise à jour par APK, mode conduite. */
import type { Platform } from '../../../../web/estompe/src/lib/platform'
import { reseauDuNavigateur } from '../../../../web/estompe/src/lib/reseau'
import { debugStore } from '../../crates/core/ts/tauri'
import { iaTauri } from '../../crates/core/ts/ia'
import { ESPACE_IA } from '../../../../web/estompe/src/sections/ia/ia'
import { ia } from '../../../../web/estompe/src/sections/ia/ia.svelte'
import IaNav from '../../../../web/estompe/src/sections/ia/IaNav.svelte'
import IaPage from '../../../../web/estompe/src/sections/ia/IaPage.svelte'
import { contenusIa, pagesIa } from '../../../../web/estompe/src/sections/ia/recherche'
import { auth } from './auth'
import { nativeBridge, nativeSession } from './bridge'
import { dicteeAndroid, type PontDictee } from './dictee'
import { castAndroid } from './diffusion'
import { openFromNotification, setupLinks } from './links'
import { notifications } from './notifications'
import SettingsDrive from './SettingsDrive.svelte'
import SettingsPellicule from './SettingsPellicule.svelte'
import { parseEtat } from './pellicule'
import { photosRecues } from './recues'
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
  spaces: [{ id: ESPACE_IA, title: 'IA locale', icon: 'ia', visible: () => true, pastille: () => (ia.nouveau ? 'Du nouveau dans l’IA locale' : ''), nav: IaNav, page: IaPage, pages: pagesIa, contenus: contenusIa }],
  ia: iaTauri(false),
  slots: { get settingsIndex() { const b = nativeBridge(); return { notifications: b?.driveSettings ? ['Lire le contenu', "Confirmer avant d'envoyer", 'Activer automatiquement à la connexion Bluetooth de la voiture'] : [], voice: b?.pipState ? ["Lecteur flottant quand je quitte l'application"] : [], debug: b?.bgAudioUpdate ? ['Son de 2Gether en arrière-plan, écran éteint'] : [] } }, get settingsNotifications() { return nativeBridge()?.driveSettings ? SettingsDrive : undefined }, get settingsVoice() { return nativeBridge()?.pipState ? SettingsPlayer : undefined }, get settingsDebug() { return nativeBridge()?.bgAudioUpdate ? SettingsBgAudio : undefined },
    settingsPages: [{ id: 'pellicule', label: 'Sauvegarde des photos', icon: 'image', index: ['Pellicule', 'Photos', 'Vidéos', 'Sauvegarde automatique', 'Sauvegarder les photos et vidéos dans Pellicule', 'Seulement en Wi-Fi', 'Dossiers sauvegardés', 'Suppressions venues de Pellicule', 'Écran d’accueil'], visible: () => parseEtat(nativeBridge()?.pelliculeEtat?.() ?? '').disponible, page: SettingsPellicule }] },
  voiceCall,
  enregistrement,
  cast: castAndroid,
  start() { setupLinks(); setupVoiceCall(); setupPip(); setupBgAudio(); setupRetour() },
  windows: {},
  restoresLastView: () => true,
  retourNatif: true,
  openFromNotification,
  cancelNotification: (conv) => nativeBridge()?.cancelConv(conv),
  photosRecues,
  network: reseauDuNavigateur,
  reportShortcut: false,
  micHelp: " Autorise-le dans les réglages d'Android › Applications › Plbls › Autorisations.",
  label: () => 'app Android',
  dictee: dicteeAndroid(() => { const b = nativeBridge(); return b?.dicteeDisponible ? (b as PontDictee) : undefined }),
  pttNote: "La touche ne fonctionne que lorsque l'onglet Plbls est actif. Dans le champ de message, choisis une touche qui n'écrit rien, comme F8. Pour parler depuis un jeu ou une autre fenêtre, utilise l'application PC.",
}
