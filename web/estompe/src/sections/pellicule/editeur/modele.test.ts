import { describe, expect, it } from 'vitest'
import { combler } from './gomme'
import { basculer, contient } from './editeur.svelte'
import { trouverCiel } from './masques'
import { ajusterFormat, ameliorer, copiable, couleurFiltre, interpoler, inverse, matriceSortie, neutre, normaliser, ouvrirRetouche, pivoter, projeter, retourner, tableCourbes, tailleTournee, versSource, type Point, type Retouche } from './modele'

const W = 400, H = 300
const COINS: Point[] = [[0, 0], [1, 0], [0, 1], [1, 1], [0.3, 0.7]]
const proche = (a: Point, b: Point, n = 4) => { expect(a[0]).toBeCloseTo(b[0], n); expect(a[1]).toBeCloseTo(b[1], n) }

describe('géométrie', () => {
  it('sans réglage, la sortie est la source', () => { for (const p of COINS) proche(projeter(matriceSortie({}, W, H), p), p) })

  it('un quart de tour horaire amène le bas gauche en haut à gauche', () => {
    proche(projeter(versSource({ turn: 90 }, W, H), [0, 0]), [0, 1])
    proche(projeter(versSource({ turn: 90 }, W, H), [1, 0]), [0, 0])
  })

  const cas: Retouche = { crop: [0.1, 0.2, 0.5, 0.6], straighten: 7, tiltX: 30, tiltY: -20 }
  it.each([['droite', cas], ['en miroir', { ...cas, flip: true }], ['tournée', { ...cas, turn: 90 }], ['tournée en miroir', { ...cas, turn: 270, flip: true }]])('pivoter tourne l’image affichée, retouche %s', (_n, r) => {
    const avant = matriceSortie(r, W, H), apres = matriceSortie(pivoter(r), W, H)
    for (const [x, y] of COINS) proche(projeter(apres, [1 - y, x]), projeter(avant, [x, y]), 3)
  })

  it.each([['droite', cas], ['tournée', { ...cas, turn: 90 }]])('retourner fait le miroir de l’image affichée, retouche %s', (_n, r) => {
    const avant = matriceSortie(r, W, H), apres = matriceSortie(retourner(r), W, H)
    for (const [x, y] of COINS) proche(projeter(apres, [1 - x, y]), projeter(avant, [x, y]), 3)
  })

  it('redresser et mettre en perspective ne laisse aucun coin vide', () => {
    for (const straighten of [-45, -10, 3, 45]) for (const tiltX of [-100, 0, 60]) for (const tiltY of [0, 100]) {
      const m = versSource({ straighten, tiltX, tiltY }, W, H)
      for (const p of COINS) for (const v of projeter(m, p)) { expect(v).toBeGreaterThan(-1e-4); expect(v).toBeLessThan(1.0001) }
    }
  })

  it('l’inverse ramène au point de départ', () => {
    const m = matriceSortie({ turn: 90, flip: true, straighten: 12, tiltX: 40, crop: [0.1, 0.1, 0.5, 0.7] }, W, H)
    for (const p of COINS) proche(projeter(inverse(m), projeter(m, p)), p)
  })

  it('ajuste le cadre à un format sans sortir de l’image', () => {
    const [x, y, l, h] = ajusterFormat([0.8, 0, 0.2, 1], 1, W, H)
    expect((l * W) / (h * H)).toBeCloseTo(1)
    expect(x + l).toBeLessThanOrEqual(1)
    expect(y).toBe(0)
    expect(tailleTournee({ turn: 90 }, W, H)).toEqual([H, W])
  })
})

describe('réglages', () => {
  it('écarte ce qui est neutre, inconnu ou hors bornes', () => {
    expect(normaliser(null)).toEqual({})
    expect(normaliser({ exposure: 0, contrast: 900, grain: -5, filter: 'inconnu', curves: { rgb: [[0, 0], [1, 1]] }, zones: { sky: { exposure: 0 } }, crop: [0, 0, 1, 1], local: { light: 30 }, notes: [{ tool: 'pen', points: [] }] })).toEqual({ contrast: 100 })
    expect(neutre({ brightness: 0, turn: 360 })).toBe(true)
    expect(neutre({ strokes: [{ tool: 'erase', size: 0.1, soft: 0, points: [[0.5, 0.5]] }] })).toBe(false)
  })

  it('reprend une retouche de l’ancien éditeur et une rotation posée après coup', () => {
    expect(ouvrirRetouche({ brightness: 20, filter: 'bw' }, 90, false)).toEqual({ brightness: 20, filter: 'bw', turn: 90 })
    expect(ouvrirRetouche({ turn: 90, crop: [0, 0, 0.5, 1] }, 90, true)).toEqual({ turn: 180, crop: [0, 0, 1, 0.5] })
  })

  it('ne copie ni cadrage, ni pinceau, ni annotation', () => {
    expect(copiable({ exposure: 5, crop: [0, 0, 0.5, 0.5], turn: 90, straighten: 3, strokes: [{ tool: 'light', size: 0.1, soft: 0, points: [[0, 0]] }], local: { light: 20 }, notes: [{ tool: 'pen', color: '#ffffff', size: 0.1, points: [[0, 0]] }] })).toEqual({ exposure: 5 })
  })

  it('une suggestion s’ajoute puis se retire sans toucher au reste', () => {
    const mod = { contrast: 15, zones: { sky: { exposure: -20 } } }
    const avec = basculer({ exposure: 5, zones: { subject: { warmth: 3 } } }, mod)
    expect(contient(avec, mod)).toBe(true)
    expect(normaliser(basculer(avec, mod))).toEqual({ exposure: 5, zones: { subject: { warmth: 3 } } })
  })

  it('courbe droite neutre, courbe levée monotone, filtre nul neutre', () => {
    expect([...interpoler([[0, 0], [1, 1]])]).toEqual(Array.from({ length: 256 }, (_, i) => i))
    const t = interpoler([[0, 0], [0.3, 0.6], [1, 1]])
    expect(t[77]).toBeGreaterThan(145)
    for (let i = 1; i < 256; i++) expect(t[i]).toBeGreaterThanOrEqual(t[i - 1])
    expect(tableCourbes(undefined).slice(400, 404)).toEqual(new Uint8Array([100, 100, 100, 255]))
    expect(couleurFiltre('bw', 0)).toEqual({ m: [1, 0, 0, 0, 1, 0, 0, 0, 1], o: 0 })
  })

  it('améliore une image sombre en l’éclaircissant', () => {
    const px = new Uint8ClampedArray(400).map((_, i) => (i % 4 === 3 ? 255 : 20 + (i % 60)))
    expect(ameliorer(px).exposure).toBeGreaterThan(10)
  })
})

describe('outils locaux', () => {
  it('comble un trou avec la texture autour, sans toucher au reste', async () => {
    const l = 60, h = 60
    const vrai = (x: number) => (Math.floor(x / 4) % 2 ? 200 : 60)
    const px = new Uint8ClampedArray(l * h * 4), trou = new Uint8Array(l * h)
    for (let y = 0; y < h; y++) for (let x = 0; x < l; x++) {
      const k = y * l + x
      trou[k] = x > 24 && x < 36 && y > 24 && y < 36 ? 1 : 0
      px.set(trou[k] ? [255, 0, 0, 255] : [vrai(x), vrai(x), vrai(x), 255], k * 4)
    }
    expect(await combler(px, l, h, trou)).toBe(true)
    let ecart = 0, n = 0
    for (let k = 0; k < l * h; k++) { const d = Math.abs(px[k * 4 + 1] - vrai(k % l)); if (trou[k]) { ecart += d; n++ } else expect(d).toBe(0) }
    expect(ecart / n).toBeLessThan(25)
  })

  it('trouve le ciel par le haut et rien dans une image verte', () => {
    const l = 40, h = 40
    const image = (haut: number[]) => { const px = new Uint8ClampedArray(l * h * 4); for (let k = 0; k < l * h; k++) px.set([...(k < l * 20 ? haut : [60, 110, 50]), 255], k * 4); return px }
    const ciel = trouverCiel(image([120, 170, 230]), l, h)!
    expect(ciel[5 * l + 5]).toBe(255)
    expect(ciel[30 * l + 5]).toBe(0)
    expect(trouverCiel(image([60, 110, 50]), l, h)).toBeNull()
  })
})
