import type { CaptureDriver } from '../../../../web/socle/lib/platform'
import { invoke } from '../../crates/core/ts/tauri'
import { ecouter, kde, wayland } from './pont'

const liste = {
  listSources: () => invoke<Awaited<ReturnType<CaptureDriver['listSources']>>>('capture_sources'),
  thumbUrl: (id: string) => invoke<string>('capture_miniature', { id }),
}

let oublier: (() => void) | undefined

const parKwin: CaptureDriver = {
  ...liste,
  sansSon: true,
  repli: true,
  start(url, token, id, fps, height, bitrate, _audio, motion, fin) {
    oublier?.()
    oublier = ecouter('partage-natif-fin', fin)
    return invoke('screen_native_start', { url, token, id, fps, height, bitrate, motion })
  },
  stop: () => invoke('screen_native_stop'),
}

const parElectron: CaptureDriver = { ...liste, designer: (id) => invoke('capture_choisir', { id }) }

export const capture: CaptureDriver | undefined = wayland ? (kde ? parKwin : undefined) : parElectron
