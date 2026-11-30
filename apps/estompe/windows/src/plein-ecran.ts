export type FenetrePleinEcran = {
  isMaximized(): Promise<boolean>
  maximize(): Promise<void>
  unmaximize(): Promise<void>
  setShadow(actif: boolean): Promise<void>
  setFullscreen(actif: boolean): Promise<void>
}

export function pleinEcranFenetre() {
  let remaximiser = false
  return async (f: FenetrePleinEcran, actif: boolean) => {
    if (actif) {
      remaximiser = await f.isMaximized().catch(() => false)
      if (remaximiser) await f.unmaximize().catch(() => {})
      await f.setShadow(false).catch(() => {})
      await f.setFullscreen(true).catch(() => {})
      return
    }
    await f.setFullscreen(false).catch(() => {})
    await f.setShadow(true).catch(() => {})
    if (remaximiser) await f.maximize().catch(() => {})
    remaximiser = false
  }
}
