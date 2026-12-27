import type { NotificationDriver } from '../../../../web/estompe/src/lib/platform'

export const notifications: NotificationDriver = {
  push: null,
  testable: true,
  supported: () => true,
  needsGesture: () => false,
  ask: async () => true,
  async show(n) {
    const { sendNotification } = await import('@tauri-apps/plugin-notification')
    sendNotification({ title: n.title, body: n.body })
  },
  async setBadge(n) {
    const { getCurrentWindow } = await import('@tauri-apps/api/window')
    await getCurrentWindow().setBadgeCount(n || undefined).catch((e) => console.warn('pastille du Dock impossible', e))
  },
}
