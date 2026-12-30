import type { CaptureDriver } from '../../../../web/socle/lib/platform'
import { invoke } from '../../crates/core/ts/tauri'
import { wayland } from './pont'

export const capture: CaptureDriver | undefined = wayland ? undefined : {
  listSources: () => invoke('capture_sources'),
  thumbUrl: (id) => invoke('capture_miniature', { id }),
  designer: (id) => invoke('capture_choisir', { id }),
}
