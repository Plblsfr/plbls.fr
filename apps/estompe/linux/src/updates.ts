import type { UpdateDriver } from '../../../../web/socle/lib/platform'
import { adresseMisesAJour } from '../../../../web/socle/lib/config'
import { invoke, nativeFetch } from '../../crates/core/ts/tauri'
import { ecouter } from './pont'

export const updates: UpdateDriver = {
  installOnBlock: false,
  installLabel: 'Installer et redémarrer',
  async fetchRemote() {
    const r = await nativeFetch(`${adresseMisesAJour()}/linux.json`)
    if (!r.ok) throw new Error(`linux.json : HTTP ${r.status}`)
    return r.json()
  },
  async install(_, progression) {
    const arreter = ecouter('maj', progression)
    try { await invoke('maj_installer') } finally { arreter() }
    return false
  },
}
