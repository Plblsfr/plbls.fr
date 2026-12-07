import { onBackButtonPress } from '@tauri-apps/api/app'
import { retour } from '../../../../web/estompe/src/lib/retour'
import { nativeBridge } from './bridge'

export function setupRetour() {
  onBackButtonPress(({ canGoBack }) => {
    if (retour(canGoBack) === 'quitter') nativeBridge()?.arrierePlan?.()
  }).catch(() => {})
}
