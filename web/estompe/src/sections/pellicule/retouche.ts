export type Cadre = [number, number, number, number]
export type FiltreRetouche = 'bw' | 'sepia' | 'vivid' | 'fade' | 'vintage' | 'warm'
export interface Retouche { crop?: Cadre; brightness?: number; contrast?: number; saturation?: number; filter?: FiltreRetouche }

export const FILTRES: { valeur: FiltreRetouche | ''; label: string; css: string }[] = [
  { valeur: '', label: 'Aucun', css: '' },
  { valeur: 'bw', label: 'Noir et blanc', css: 'grayscale(1)' },
  { valeur: 'sepia', label: 'Sépia', css: 'sepia(0.8)' },
  { valeur: 'vivid', label: 'Éclatant', css: 'saturate(1.5) contrast(1.1)' },
  { valeur: 'fade', label: 'Doux', css: 'contrast(0.85) brightness(1.08) saturate(0.8)' },
  { valeur: 'vintage', label: 'Ancien', css: 'sepia(0.35) contrast(1.1) saturate(0.85)' },
  { valeur: 'warm', label: 'Chaud', css: 'sepia(0.25) saturate(1.25)' },
]

export const CADRE_PLEIN: Cadre = [0, 0, 1, 1]

export function filtreCss(r: Retouche | null | undefined): string {
  if (!r) return ''
  const parts = [
    r.brightness ? `brightness(${1 + r.brightness / 200})` : '',
    r.contrast ? `contrast(${1 + r.contrast / 200})` : '',
    r.saturation ? `saturate(${1 + r.saturation / 100})` : '',
    FILTRES.find((f) => f.valeur === r.filter)?.css ?? '',
  ]
  return parts.filter(Boolean).join(' ')
}

export function tournerCadre([x, y, l, h]: Cadre): Cadre {
  return [Math.max(0, 1 - y - h), x, h, l]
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
