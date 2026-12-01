export type FenetrePleinEcran = {
  isMaximized(): Promise<boolean>
  isFullscreen(): Promise<boolean>
  maximize(): Promise<void>
  unmaximize(): Promise<void>
  setShadow(actif: boolean): Promise<void>
  setFullscreen(actif: boolean): Promise<void>
}

const PAUSE_MS = 25
const TENTATIVES = 40

const pause = (ms: number) => new Promise<void>((r) => setTimeout(r, ms))

async function attendre(condition: () => Promise<boolean>) {
  for (let i = 0; i < TENTATIVES; i++) {
    if (await condition().catch(() => true)) return true
    await pause(PAUSE_MS)
  }
  return false
}

export function pleinEcranFenetre() {
  let remaximiser = false
  return async (f: FenetrePleinEcran, actif: boolean) => {
    if (actif) {
      remaximiser = await f.isMaximized().catch(() => false)
      if (remaximiser) {
        await f.unmaximize().catch(() => {})
        await attendre(async () => !(await f.isMaximized()))
      }
      await f.setShadow(false).catch(() => {})
      await f.setFullscreen(true).catch(() => {})
      if (!(await attendre(() => f.isFullscreen()))) {
        await f.setFullscreen(true).catch(() => {})
        await attendre(() => f.isFullscreen())
      }
      return
    }
    await f.setFullscreen(false).catch(() => {})
    await attendre(async () => !(await f.isFullscreen()))
    await f.setShadow(true).catch(() => {})
    if (remaximiser) await f.maximize().catch(() => {})
    remaximiser = false
  }
}
