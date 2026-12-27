import { router } from '../../../../web/estompe/src/lib/route.svelte'
import { nativeBridge } from './bridge'

export { linkAction, setupLinks } from '../../crates/core/ts/liens'

/** Ouvre la conversation de la notification qui a lancé l'app. */
export function openFromNotification(): boolean {
  const url = nativeBridge()?.takeOpenUrl()
  if (!url?.startsWith('/#/')) return false
  router.go(url.slice(1))
  return true
}
