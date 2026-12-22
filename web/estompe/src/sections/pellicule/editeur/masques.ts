import type { Masque } from './rendu'

const BASE = import.meta.env.BASE_URL + 'mediapipe'

export function reduire(source: CanvasImageSource & { width: number; height: number }, cote: number): CanvasRenderingContext2D {
  const k = Math.min(1, cote / Math.max(source.width, source.height))
  const c = Object.assign(document.createElement('canvas'), { width: Math.max(1, Math.round(source.width * k)), height: Math.max(1, Math.round(source.height * k)) })
  const ctx = c.getContext('2d', { willReadFrequently: true })!
  ctx.imageSmoothingQuality = 'high'
  ctx.drawImage(source, 0, 0, c.width, c.height)
  return ctx
}

export function adoucir(d: Uint8Array, l: number, h: number, r: number): Uint8Array {
  let a = Float32Array.from(d)
  for (const [pas, n, autres, saut] of [[1, l, h, l], [l, h, l, 1]]) {
    const b = new Float32Array(a.length)
    for (let i = 0; i < autres; i++) for (let j = 0; j < n; j++) {
      let s = 0
      for (let k = -r; k <= r; k++) s += a[i * saut + Math.min(n - 1, Math.max(0, j + k)) * pas]
      b[i * saut + j * pas] = s / (2 * r + 1)
    }
    a = b
  }
  return Uint8Array.from(a, Math.round)
}

export function trouverCiel(px: Uint8ClampedArray, l: number, h: number): Uint8Array | null {
  const ciel = new Uint8Array(l * h)
  const lum = (i: number) => px[i * 4] * 0.2126 + px[i * 4 + 1] * 0.7152 + px[i * 4 + 2] * 0.0722
  const possible = (i: number) => {
    const [r, g, b] = [px[i * 4], px[i * 4 + 1], px[i * 4 + 2]]
    const vert = g > r * 1.04 && g > b * 1.04
    return !vert && ((lum(i) > 60 && (b >= r * 0.92 || lum(i) > 150)) || (b > 40 && b > r * 1.3 && b > g * 1.1))
  }
  const ecart = (a: number, b: number) => Math.abs(px[a * 4] - px[b * 4]) + Math.abs(px[a * 4 + 1] - px[b * 4 + 1]) + Math.abs(px[a * 4 + 2] - px[b * 4 + 2])
  const pile: number[] = []
  for (let x = 0; x < l; x++) if (possible(x)) { ciel[x] = 255; pile.push(x) }
  if (pile.length < l * 0.2) return null
  let n = pile.length
  while (pile.length) {
    const i = pile.pop()!, x = i % l
    for (const [q, dedans] of [[i - 1, x > 0], [i + 1, x < l - 1], [i - l, i >= l], [i + l, i < l * (h - 1)]] as const) {
      if (!dedans || ciel[q] || !possible(q) || ecart(i, q) > 26) continue
      ciel[q] = 255
      n++
      pile.push(q)
    }
  }
  return n > l * h * 0.03 ? ciel : null
}

export function masqueCiel(source: HTMLCanvasElement): Masque | null {
  const ctx = reduire(source, 512)
  const { width: l, height: h } = ctx.canvas
  const m = trouverCiel(ctx.getImageData(0, 0, l, h).data, l, h)
  return m && { data: adoucir(m, l, h, 2), l, h }
}

export async function masqueSujet(source: HTMLCanvasElement): Promise<Masque | null> {
  const vision = await import('@mediapipe/tasks-vision')
  const fichiers = await vision.FilesetResolver.forVisionTasks(BASE)
  const seg = await vision.ImageSegmenter.createFromOptions(fichiers, {
    baseOptions: { modelAssetPath: `${BASE}/selfie_segmenter_landscape.tflite`, delegate: 'CPU' },
    runningMode: 'IMAGE',
    outputCategoryMask: false,
    outputConfidenceMasks: true,
  })
  try {
    const res = seg.segment(reduire(source, 512).canvas)
    const masques = res.confidenceMasks ?? []
    const i = seg.getLabels().findIndex((x) => /person|selfie|foreground/i.test(x))
    const m = masques[Math.min(i >= 0 ? i : 1, masques.length - 1)]
    if (!m) return null
    const f = m.getAsFloat32Array()
    const data = Uint8Array.from(f, (v) => Math.round(255 * Math.min(1, Math.max(0, (v - 0.2) / 0.5))))
    const { width: l, height: h } = m
    res.close()
    return data.reduce((s, v) => s + (v > 128 ? 1 : 0), 0) > data.length * 0.01 ? { data, l, h } : null
  } finally { seg.close() }
}
