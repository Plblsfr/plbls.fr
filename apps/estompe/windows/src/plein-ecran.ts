export type Cadre = { x: number; y: number; largeur: number; hauteur: number }

export type FenetrePleinEcran = {
  isMaximized(): Promise<boolean>
  isFullscreen(): Promise<boolean>
  maximize(): Promise<void>
  unmaximize(): Promise<void>
  setShadow(actif: boolean): Promise<void>
  setFullscreen(actif: boolean): Promise<void>
  cadre(): Promise<Cadre | null>
  ecran(): Promise<Cadre | null>
}

const PAUSE_MS = 25
const TENTATIVES = 40
const ESSAIS = 3

const pause = (ms: number) => new Promise<void>((r) => setTimeout(r, ms))

async function attendre(condition: () => Promise<boolean>) {
  for (let i = 0; i < TENTATIVES; i++) {
    if (await condition().catch(() => true)) return true
    await pause(PAUSE_MS)
  }
  return false
}

export function couvreEcran(cadre: Cadre | null, ecran: Cadre | null) {
  if (!cadre || !ecran) return true
  return cadre.x <= ecran.x + 1 && cadre.y <= ecran.y + 1 && cadre.x + cadre.largeur >= ecran.x + ecran.largeur - 1 && cadre.y + cadre.hauteur >= ecran.y + ecran.hauteur - 1
}

async function pleinEcranComplet(f: FenetrePleinEcran) {
  if (await f.isMaximized().catch(() => false)) return false
  if (!(await f.isFullscreen().catch(() => true))) return false
  return couvreEcran(await f.cadre().catch(() => null), await f.ecran().catch(() => null))
}

export function pleinEcranFenetre() {
  let entree = false
  let remaximiser = false
  const basculer = async (f: FenetrePleinEcran, actif: boolean) => {
    if (actif) {
      if (!entree) remaximiser = await f.isMaximized().catch(() => false)
      entree = true
      for (let essai = 0; essai < ESSAIS; essai++) {
        if (await f.isMaximized().catch(() => false)) {
          if (await f.isFullscreen().catch(() => false)) {
            await f.setFullscreen(false).catch(() => {})
            await attendre(async () => !(await f.isFullscreen()))
          }
          await f.unmaximize().catch(() => {})
          await attendre(async () => !(await f.isMaximized()))
        }
        await f.setShadow(false).catch(() => {})
        await f.setFullscreen(true).catch(() => {})
        await attendre(() => f.isFullscreen())
        if (await attendre(() => pleinEcranComplet(f)) || essai === ESSAIS - 1) return
        await f.setFullscreen(false).catch(() => {})
        await attendre(async () => !(await f.isFullscreen()))
      }
      return
    }
    await f.setFullscreen(false).catch(() => {})
    await attendre(async () => !(await f.isFullscreen()))
    await f.setShadow(true).catch(() => {})
    if (remaximiser) await f.maximize().catch(() => {})
    remaximiser = false
    entree = false
  }
  return Object.assign(basculer, { actif: () => entree })
}
