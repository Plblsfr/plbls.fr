import { CADRE_PLEIN, FILTRES, cssFiltre, tournerCadre, type Cadre } from './editeur/modele'

export { tournerCadre }
export interface Retouche { crop?: Cadre; brightness?: number; contrast?: number; saturation?: number; filter?: string }

export function filtreCss(r: Retouche | null | undefined): string {
  if (!r) return ''
  const parts = [
    r.brightness ? `brightness(${1 + r.brightness / 200})` : '',
    r.contrast ? `contrast(${1 + r.contrast / 200})` : '',
    r.saturation ? `saturate(${1 + r.saturation / 100})` : '',
    cssFiltre(FILTRES.find((f) => f.cle === (r.filter ?? '')) ?? FILTRES[0]),
  ]
  return parts.filter(Boolean).join(' ')
}

export function nettoyer(r: Retouche): Retouche | null {
  const n: Retouche = {}
  if (r.crop?.some((v, i) => Math.abs(v - CADRE_PLEIN[i]) > 1e-4)) n.crop = r.crop.map((v) => Math.floor(v * 1e4 + 1e-6) / 1e4) as Cadre
  if (r.brightness) n.brightness = r.brightness
  if (r.contrast) n.contrast = r.contrast
  if (r.saturation) n.saturation = r.saturation
  if (r.filter) n.filter = r.filter
  return Object.keys(n).length ? n : null
}

export function dessiner(canvas: HTMLCanvasElement, img: HTMLImageElement, rotation: number, cadre: Cadre = CADRE_PLEIN) {
  const [w, h] = [img.naturalWidth, img.naturalHeight]
  const [W, H] = rotation % 180 ? [h, w] : [w, h]
  const [x, y, l, hc] = cadre
  canvas.width = Math.max(1, Math.round(l * W))
  canvas.height = Math.max(1, Math.round(hc * H))
  const ctx = canvas.getContext('2d')!
  ctx.setTransform(1, 0, 0, 1, -x * W + W / 2, -y * H + H / 2)
  ctx.rotate((rotation * Math.PI) / 180)
  ctx.drawImage(img, -w / 2, -h / 2)
}

export async function charger(url: string): Promise<HTMLImageElement> {
  const img = new Image()
  img.src = url
  await img.decode()
  return img
}
