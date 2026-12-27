import type { IaDriver } from '../../../../../web/estompe/src/lib/platform'
import { canal, invoke } from './tauri'

export function iaTauri(importer: boolean): IaDriver {
  return {
    invoke: (cmd, args) => invoke(cmd, args),
    canal,
    ...(importer ? { importer: (genre: 'texte' | 'images' | 'loras' | 'videos') => invoke<string | null>('ia_importer', { genre }) } : {}),
  }
}
