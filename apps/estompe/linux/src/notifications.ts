import type { NotificationDriver } from '../../../../web/socle/lib/platform'
import { router } from '../../../../web/socle/lib/route.svelte'
import { invoke } from '../../crates/core/ts/tauri'

export const notifications: NotificationDriver = {
  push: null,
  testable: true,
  supported: () => true,
  needsGesture: () => false,
  ask: async () => true,
  async show(n) {
    const w = new Notification(n.title, { body: n.body, tag: n.tag, icon: n.icon || '/icon.svg', silent: true })
    w.onclick = () => {
      void invoke('montrer')
      router.go(n.href)
      w.close()
    }
  },
  setBadge: (n) => invoke('pastille', { n }),
}
