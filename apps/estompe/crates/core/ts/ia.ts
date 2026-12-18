import type { IaDriver } from '../../../../../web/estompe/src/lib/platform'
import { invoke } from './tauri'

export function iaTauri(importer: boolean): IaDriver {
  return {
    invoke: (cmd, args) => invoke(cmd, args),
    async canal(recevoir) {
      const { Channel } = await import('@tauri-apps/api/core')
      const c = new Channel<Parameters<typeof recevoir>[0]>()
      c.onmessage = recevoir
      return c
    },
    ...(importer ? { importer: (genre: 'texte' | 'images' | 'loras' | 'videos') => invoke<string | null>('ia_importer', { genre }) } : {}),
  }
}
