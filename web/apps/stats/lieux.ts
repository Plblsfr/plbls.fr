type Trace = CanvasRenderingContext2D
type Dessin = (c: Trace, l: number) => void

export interface Lieu { haut: string; bas: string; lueur: string; eau: string; calme: number; aurore?: number; loin: Dessin; pres: Dessin }

const LUMIERE = ['#ffc774', '#ffdc9e', '#ffb055']
const hasard = (n: number) => { const v = Math.sin(n * 127.1 + 11.7) * 43758.5453; return v - Math.floor(v) }

function poly(c: Trace, couleur: string, ...p: number[]) {
  c.fillStyle = couleur
  c.beginPath()
  for (let k = 0; k < p.length; k += 2) c.lineTo(p[k], p[k + 1])
  c.fill()
}
function trait(c: Trace, couleur: string, epaisseur: number, ...p: number[]) {
  c.strokeStyle = couleur
  c.lineWidth = epaisseur
  c.beginPath()
  for (let k = 0; k < p.length; k += 2) c.lineTo(p[k], p[k + 1])
  c.stroke()
}
const bloc = (c: Trace, couleur: string, x: number, y: number, l: number, h: number) => { c.fillStyle = couleur; c.fillRect(x, y - h, l, h) }
function disque(c: Trace, couleur: string, x: number, y: number, r: number, de = 0, a = Math.PI * 2) { c.fillStyle = couleur; c.beginPath(); c.arc(x, y, r, de, a); c.fill() }
const dome = (c: Trace, couleur: string, x: number, y: number, r: number) => disque(c, couleur, x, y, r, Math.PI, 0)
const lampe = (c: Trace, x: number, y: number, r = 0.8, couleur = LUMIERE[1]) => { disque(c, couleur, x, y, r) }
const serie = (n: number, f: (k: number) => void) => { for (let k = 0; k < n; k++) f(k) }

function fenetres(c: Trace, x: number, y: number, l: number, h: number, pas = 3, part = 0.42) {
  for (let a = x + pas * 0.5; a < x + l - pas * 0.4; a += pas) for (let b = y - pas * 0.8; b > y - h + pas * 0.6; b -= pas) {
    const n = hasard(a * 7.3 + b * 3.1)
    if (n < part) bloc(c, LUMIERE[Math.floor(n * 97) % 3], a, b, pas * 0.42, pas * 0.5)
  }
}
function immeubles(c: Trace, l: number, couleur: string, min: number, max: number, graine: number, toit = false) {
  let n = graine
  for (let x = -l; x < l; n++) {
    const large = 7 + hasard(n) * 9
    const haut = min + (max - min) * hasard(n + 0.5) ** 2
    bloc(c, couleur, x, 0, large + 0.3, haut)
    if (toit) poly(c, couleur, x, -haut, x + large * 0.2, -haut - 4, x + large * 0.8, -haut - 4, x + large + 0.3, -haut)
    fenetres(c, x + 0.6, 0, large - 1.2, haut, 2.7)
    x += large
  }
}
function relief(c: Trace, l: number, couleur: string, base: number, amplitude: number, pas: number, graine: number, neige = '') {
  const s: [number, number][] = []
  for (let x = -l - pas, n = 0; x <= l + pas; x += pas, n++) s.push([x + (hasard(n + graine) - 0.5) * pas * 0.5, -base - amplitude * (n % 2 ? 0.55 + 0.45 * hasard(n * 3 + graine) : 0.25 * hasard(n * 5 + graine))])
  poly(c, couleur, -l - pas, 2, ...s.flat(), l + pas, 2)
  if (neige) for (let n = 1; n < s.length - 1; n += 2) {
    const [g, [x, y], d] = [s[n - 1], s[n], s[n + 1]]
    const v = (k: number, t: number) => [0, 1].map((i) => [x, y][i] + (g[i] - [x, y][i]) * k * (1 - t) + (d[i] - [x, y][i]) * k * t)
    poly(c, neige, x, y, ...v(0.46, 0), ...v(0.3, 0.28), ...v(0.52, 0.5), ...v(0.3, 0.7), ...v(0.46, 1))
  }
}
function dunes(c: Trace, l: number, couleur: string, base: number, amplitude: number, graine: number) {
  c.fillStyle = couleur
  c.beginPath()
  c.moveTo(-l, 2)
  for (let x = -l; x <= l + 4; x += 4) c.lineTo(x, -base - amplitude * (0.5 + 0.3 * Math.sin(x * 0.031 + graine) + 0.2 * Math.sin(x * 0.073 + graine * 3)))
  c.lineTo(l + 4, 2)
  c.fill()
}
const sapin = (c: Trace, x: number, y: number, h: number, couleur = '#0c1626', neige = '') => serie(3, (k) => {
  const b = y - h * (0.1 + k * 0.26), l = h * (0.27 - k * 0.065)
  poly(c, couleur, x - l, b, x, b - h * 0.42, x + l, b)
  if (neige) poly(c, neige, x - l * 0.5, b - h * 0.21, x, b - h * 0.42, x + l * 0.5, b - h * 0.21, x, b - h * 0.27)
})
const foret = (c: Trace, l: number, h: number, graine: number, couleur?: string, neige?: string) => serie(Math.ceil(l / 4), (k) => sapin(c, -l + k * 8 + hasard(k + graine) * 6, 1, h * (0.55 + hasard(k * 3 + graine) * 0.6), couleur, neige))
function palmier(c: Trace, x: number, h: number, couleur: string) {
  c.strokeStyle = couleur
  c.lineCap = 'round'
  c.lineWidth = 1.5
  c.beginPath(); c.moveTo(x, 1); c.quadraticCurveTo(x + h * 0.04, -h * 0.5, x + h * 0.12, -h); c.stroke()
  c.lineWidth = 1.3
  for (const [dx, dy] of [[-0.34, 0.1], [-0.28, -0.1], [-0.1, -0.2], [0.12, -0.2], [0.3, -0.08], [0.34, 0.12], [-0.2, 0.24], [0.2, 0.25]]) {
    c.beginPath(); c.moveTo(x + h * 0.12, -h); c.quadraticCurveTo(x + h * (0.12 + dx * 0.55), -h + h * (dy - 0.12), x + h * (0.12 + dx), -h + h * dy); c.stroke()
  }
}
function cable(c: Trace, couleur: string, x1: number, x2: number, haut: number, bas: number, tablier: number) {
  const y = (t: number) => -bas - (haut - bas) * (2 * t - 1) ** 2
  serie(24, (k) => { const t = k / 24, u = (k + 1) / 24; trait(c, couleur, 0.9, x1 + (x2 - x1) * t, y(t), x1 + (x2 - x1) * u, y(u)); trait(c, couleur, 0.3, x1 + (x2 - x1) * t, y(t), x1 + (x2 - x1) * t, -tablier); if (k % 2) lampe(c, x1 + (x2 - x1) * t, y(t), 0.55) })
}

const paris: Lieu = {
  haut: '#0a0b26', bas: '#4a1c4e', lueur: '#c0566a', eau: '#c8ccff', calme: 0.5,
  loin: (c, l) => immeubles(c, l, '#1c1334', 7, 20, 3, true),
  pres(c, l) {
    const s = (y: number) => 1.6 + 15 * (1 - y / 88) ** 2.6
    serie(29, (k) => {
      const y = k * 3, a = s(y), b = s(y + 3), or = k % 2 ? '#e79a45' : '#ffc46b'
      if (y >= 9 || k < 3) for (const d of [-1, 1]) {
        const e = y < 50 ? Math.max(1.4, a * 0.3) : a
        poly(c, '#7a431f', d * a, -y, d * b, -y - 3.1, d * (b - e), -y - 3.1, d * (a - e), -y)
        trait(c, or, 0.55, d * a, -y, d * (b - e), -y - 3); trait(c, or, 0.55, d * (a - e), -y, d * b, -y - 3); trait(c, or, 0.5, d * a, -y, d * b, -y - 3)
      }
    })
    c.strokeStyle = '#ffc46b'; c.lineWidth = 1.3; c.beginPath(); c.arc(0, -2, 10, Math.PI * 1.08, Math.PI * 1.92); c.stroke()
    bloc(c, '#ffcf83', -10, -19, 20, 2.4); bloc(c, '#ffcf83', -5.4, -42, 10.8, 2); bloc(c, '#ffdc9e', -2.4, -84, 4.8, 3.4); trait(c, '#ffdc9e', 0.8, 0, -86, 0, -97); lampe(c, 0, -97, 1.3, '#ffffff')
    immeubles(c, l, '#0f0a20', 3, 9, 41, true)
  },
}
const newYork: Lieu = {
  haut: '#050a22', bas: '#1d2c63', lueur: '#4d6fc4', eau: '#b8d2ff', calme: 0.45,
  loin(c, l) {
    immeubles(c, l, '#141c40', 14, 52, 7)
    const t = '#1a2450'
    bloc(c, t, -9, 0, 18, 46); bloc(c, t, -6.5, 0, 13, 60); bloc(c, t, -4, 0, 8, 70); poly(c, t, -3, -70, 0, -80, 3, -70); trait(c, '#9fc0ff', 0.7, 0, -78, 0, -94); fenetres(c, -8, 0, 16, 45, 2.4, 0.6); fenetres(c, -5.6, -46, 11, 14, 2.4, 0.75); fenetres(c, -3.6, -60, 7, 10, 2.2, 0.9)
    bloc(c, '#182148', 34, 0, 12, 56); poly(c, '#182148', 34, -56, 40, -76, 46, -56); fenetres(c, 34.6, 0, 11, 54, 2.5, 0.55); serie(4, (k) => { c.strokeStyle = '#ffe6b0'; c.lineWidth = 0.7; c.beginPath(); c.arc(40, -56 - k * 4, 5 - k * 1.2, Math.PI, 0); c.stroke() })
    bloc(c, '#161f45', -52, 0, 13, 64); fenetres(c, -51.4, 0, 12, 62, 2.6, 0.5)
  },
  pres(c, l) {
    const t = '#0a0d22'
    for (const x of [-62, 62]) { bloc(c, t, x - 5, 2, 10, 38); bloc(c, t, x - 6.5, -36, 13, 3); for (const d of [-2.2, 2.2]) { c.fillStyle = '#23336f'; c.beginPath(); c.moveTo(x + d - 1.3, -11); c.lineTo(x + d - 1.3, -24); c.quadraticCurveTo(x + d, -29, x + d + 1.3, -24); c.lineTo(x + d + 1.3, -11); c.fill() } }
    cable(c, '#33427f', -62, 62, 36, 10, 9); cable(c, '#33427f', -186, -62, 36, 10, 9); cable(c, '#33427f', 62, 186, 36, 10, 9)
    bloc(c, t, -l, -7, l * 2, 3); serie(Math.ceil(l / 5), (k) => lampe(c, -l + k * 10, -10.6, 0.55))
  },
}
const alpes: Lieu = {
  haut: '#0a1236', bas: '#39407f', lueur: '#8f7fc4', eau: '#cfe0ff', calme: 0.2,
  loin(c, l) { relief(c, l, '#262f5e', 26, 62, 30, 5, '#a9b7e6'); poly(c, '#2c3568', -46, 0, -20, -50, -8, -66, 4, -92, 9, -84, 16, -60, 30, -44, 52, 0); poly(c, '#c9d5f7', 4, -92, 9, -84, 16, -60, 9, -66, 6, -54, 0, -66, -8, -58, -8, -66) },
  pres(c, l) {
    dunes(c, l, '#5a68a3', 5, 10, 2); foret(c, l, 17, 5, '#121b36', '#7f90c8')
    serie(7, (k) => {
      const x = -84 + k * 27 + hasard(k + 3) * 8, y = -3 - hasard(k * 7) * 5
      bloc(c, '#3b2230', x, y, 12, 6.5); fenetres(c, x, y, 12, 7.4, 3.2, 0.95); poly(c, '#dfe7ff', x - 2.5, y - 6, x + 6, y - 12.5, x + 14.5, y - 6, x + 6, y - 9.6)
    })
    bloc(c, '#4a3040', 3, -5, 6, 15); poly(c, '#dfe7ff', 2, -20, 6, -36, 10, -20); lampe(c, 6, -16, 1.2)
  },
}
const jetee: Lieu = {
  haut: '#170a32', bas: '#7a2450', lueur: '#ff7a5c', eau: '#ffd2dc', calme: 0.5,
  loin: (c, l) => { dunes(c, l, '#3a1642', 6, 16, 4); serie(40, (k) => lampe(c, -l + hasard(k) * l * 2, -3 - hasard(k + 50) * 8, 0.5)) },
  pres(c, l) {
    const y = -46, r = 34, n = 16
    trait(c, '#5b2747', 2.2, 0, y, -15, -8); trait(c, '#5b2747', 2.2, 0, y, 15, -8)
    c.lineWidth = 1.5; c.strokeStyle = '#ff9dc2'; c.beginPath(); c.arc(0, y, r, 0, 7); c.stroke(); c.lineWidth = 0.7; c.strokeStyle = '#ffd98f'; c.beginPath(); c.arc(0, y, r * 0.62, 0, 7); c.stroke()
    serie(n, (k) => { const a = (k / n) * Math.PI * 2, x2 = Math.cos(a) * r, y2 = y + Math.sin(a) * r; trait(c, k % 2 ? '#e0567f' : '#ffb14a', 0.6, 0, y, x2, y2); lampe(c, x2, y2, 1.1, '#fff0c8'); bloc(c, ['#ff7fa8', '#ffcf6e', '#8fd6ff'][k % 3], x2 - 1.8, y2 + 4.6, 3.6, 3) })
    disque(c, '#ffe3a6', 0, y, 3)
    bloc(c, '#1d0c22', -l * 0.62, -5, l * 1.24, 3.4); serie(Math.ceil(l / 5), (k) => { const x = -l * 0.61 + k * 6.2; if (x < l * 0.61) { trait(c, '#1d0c22', 0.9, x, -6, x, 2); lampe(c, x, -9.4, 0.55) } })
    poly(c, '#a8325a', 40, -8, 40, -18, 52, -27, 64, -18, 64, -8); serie(4, (k) => poly(c, '#ffd9a8', 41 + k * 6, -18, 44 + k * 6, -18, 52, -27)); fenetres(c, 40, -8, 24, 10, 3.6, 0.95)
    for (const [x, h] of [[-96, 34], [-82, 26], [-58, 30], [84, 32], [98, 25], [-130, 30], [132, 33], [-170, 26], [175, 29]]) palmier(c, x, h, '#1d0c22')
  },
}
const desert: Lieu = {
  haut: '#0b0c2b', bas: '#6a3350', lueur: '#f0905a', eau: '#ffe0b8', calme: 0.25,
  loin(c, l) {
    dunes(c, l, '#5c3345', 4, 8, 1)
    for (const [x, h, w] of [[-52, 44, 36], [6, 66, 52], [66, 34, 28]]) { poly(c, '#d38a52', x - w, 0, x, -h, x + w * 0.22, 0); poly(c, '#7c4247', x + w * 0.22, 0, x, -h, x + w, 0); serie(9, (k) => { const q = (k + 1) / 10; trait(c, '#b06f45', 0.35, x - w * q, -h * (1 - q), x + w * 0.22 * q, -h * (1 - q)) }); poly(c, '#ffd79a', x - w * 0.12, -h * 0.88, x, -h, x + w * 0.026, -h * 0.88) }
  },
  pres(c, l) {
    dunes(c, l, '#33182c', 3, 9, 5); for (const [x, h] of [[-88, 24], [-80, 17], [88, 26], [97, 19], [104, 23], [-140, 24], [150, 22]]) palmier(c, x, h, '#1a0b1a')
    serie(4, (k) => { const x = -34 + k * 15, y = -8 - Math.sin(k) * 0.8; c.fillStyle = '#1a0b1a'; c.beginPath(); c.ellipse(x, y - 4, 4, 2, 0, 0, 7); c.fill(); dome(c, '#1a0b1a', x, y - 5, 2); trait(c, '#1a0b1a', 1.1, x + 3.4, y - 4, x + 5.4, y - 8, x + 7.4, y - 8.3); for (const d of [-3, -1.8, 2, 3.2]) trait(c, '#1a0b1a', 0.6, x + d, y - 3, x + d, y + 2.6); lampe(c, x - 0.4, y - 7.6, 0.7) })
  },
}
const venise: Lieu = {
  haut: '#0d0b2e', bas: '#5b2a63', lueur: '#e0789a', eau: '#e6ccff', calme: 0.5,
  loin(c, l) { immeubles(c, l, '#2a1840', 8, 16, 13, true) },
  pres(c, l) {
    bloc(c, '#7a3b45', -52, 0, 11, 62); fenetres(c, -52, 0, 11, 40, 5.4, 0.16); bloc(c, '#e8cfc4', -53, -60, 13, 9); for (const x of [-51, -47.8, -44.6]) bloc(c, '#ffb964', x, -61, 1.9, 6); poly(c, '#4f8a80', -53, -69, -46.5, -88, -40, -69); lampe(c, -46.5, -89, 1.1)
    for (const [x, r, b] of [[8, 13, 25], [30, 8, 21], [-13, 8, 21]]) { bloc(c, '#c9a99f', x - r, 0, r * 2, b); bloc(c, '#e8cfc4', x - r * 0.9, -b, r * 1.8, 5); dome(c, '#8fa3b8', x, -b - 5, r * 0.9); dome(c, '#b5c5d6', x - r * 0.2, -b - 5, r * 0.62); bloc(c, '#e8cfc4', x - 1.6, -b - 5 - r * 0.8, 3.2, 5); lampe(c, x, -b - 11 - r * 0.8, 1); serie(Math.floor(r / 2.4), (k) => { const a = x - r + 2 + k * 4.8; bloc(c, '#ffbd6b', a, -2, 2.5, 7); dome(c, '#ffbd6b', a + 1.25, -8.9, 1.25) }) }
    for (const [x, d] of [[-l * 0.75, l * 0.62], [44, l]]) { let k = 0; for (let a = x; a < d && a < l; k++) { const w = 9 + hasard(k + x) * 6; if (a + w > -56 && a < 42) break; const h = 13 + hasard(k * 3 + x) * 11; bloc(c, ['#6e3247', '#8a4a4a', '#57305a'][k % 3], a, 0, w + 0.2, h); fenetres(c, a, 0, w, h, 3.6, 0.6); a += w } }
    for (const x of [-74, -20, 20, 62, 92]) { trait(c, '#d9a8a0', 0.9, x, 4, x + 0.6, -11); lampe(c, x + 0.6, -11, 0.8) }
    for (const x of [-32, 74]) { c.fillStyle = '#120816'; c.beginPath(); c.moveTo(x - 13, -5.5); c.quadraticCurveTo(x - 9, 1.6, x, 1.6); c.quadraticCurveTo(x + 9, 1.6, x + 13, -7); c.quadraticCurveTo(x + 8, -1.6, x, -1.6); c.quadraticCurveTo(x - 8, -1.6, x - 13, -5.5); c.fill(); trait(c, '#120816', 1.6, x + 6, -1, x + 6, -9); disque(c, '#120816', x + 6, -10.4, 1.4); lampe(c, x - 11, -5.4, 0.8) }
  },
}
const bretagne: Lieu = {
  haut: '#060d28', bas: '#24406e', lueur: '#5f8fb8', eau: '#c0dcff', calme: 0.85,
  loin(c, l) { dunes(c, l, '#132447', 2, 6, 8); serie(26, (k) => lampe(c, -l + hasard(k + 9) * l * 2, -2.4 - hasard(k + 70) * 3, 0.5)) },
  pres(c, l) {
    for (const [a, b, g] of [[-0.028, 0.1, 0.5], [Math.PI - 0.1, Math.PI + 0.028, 0.5]]) { const h = c.createRadialGradient(0, -73, 2, 0, -73, 150); h.addColorStop(0, `rgb(255 232 170 / ${g})`); h.addColorStop(1, 'rgb(255 232 170 / 0)'); c.fillStyle = h; c.beginPath(); c.moveTo(0, -73); c.arc(0, -73, 150, a, b); c.fill() }
    poly(c, '#0a1226', -46, 3, -38, -5, -26, -8, -17, -14, -4, -16, 12, -15, 22, -9, 36, -7, 47, 3)
    poly(c, '#e9e4ea', -6.4, -14, -4, -64, 4, -64, 6.4, -14); serie(3, (k) => { const y = -20 - k * 16, a = 6.1 - k * 0.76; poly(c, '#c33a4e', -a, y, -a + 0.4, y - 8, a - 0.4, y - 8, a, y) }); poly(c, 'rgb(20 12 40 / 34%)', 1.5, -14, 1, -64, 4, -64, 6.4, -14)
    bloc(c, '#1b2442', -6, -64, 12, 2.4); bloc(c, '#fff2c2', -3.4, -66, 6.8, 9); dome(c, '#c33a4e', 0, -75, 4.4); trait(c, '#c33a4e', 0.8, 0, -79, 0, -84); lampe(c, 0, -71, 2.8, '#ffffff')
    bloc(c, '#d9d3dc', 9, -12, 15, 8); poly(c, '#2b3a60', 7.6, -20, 12, -27, 21, -27, 25.4, -20); fenetres(c, 9, -12, 15, 8, 4.4, 1)
    poly(c, '#0a1226', l * 0.46, 3, l * 0.5, -10, l * 0.6, -16, l * 0.8, -20, l, -22, l, 3); serie(6, (k) => { const x = l * 0.55 + k * l * 0.075, h = 9 + hasard(k + 4) * 7; poly(c, '#1c2a4c', x, -12, x + 1, -13 - h, x + 4, -14 - h, x + 5.4, -12) })
    for (const x of [-76, -104, 62]) { poly(c, '#0a1226', x - 7, -1, x + 7, -1, x + 5, 2.4, x - 5, 2.4); trait(c, '#cfd8ee', 0.6, x, -1, x, -17); poly(c, '#e4b9a0', x + 0.8, -3, x + 0.8, -16, x + 7, -3); lampe(c, x, -17.4, 0.8) }
  },
}
const sydney: Lieu = {
  haut: '#090a2c', bas: '#472069', lueur: '#d0608f', eau: '#dcc4ff', calme: 0.5,
  loin(c, l) { immeubles(c, l, '#20153f', 8, 40, 23); trait(c, '#2b1c52', 2, -62, 0, -62, -58); bloc(c, '#3a2768', -67, -52, 10, 6); fenetres(c, -67, -52, 10, 6, 1.8, 0.9) },
  pres(c) {
    const y = (x: number, h: number, r: number) => -h * (1 - (x / r) ** 2), cx = 47, r = 58, f = '#54407a'
    c.save(); c.translate(cx, 0)
    serie(30, (k) => { const a = -r + (k * r) / 15, b = a + r / 15; trait(c, f, 1.5, a, y(a, 44, r) - 9, b, y(b, 44, r) - 9); trait(c, f, 1, a, y(a, 36, r) - 6, b, y(b, 36, r) - 6); trait(c, f, 0.6, a, y(a, 44, r) - 9, b, y(b, 36, r) - 6); trait(c, f, 0.5, a, y(a, 36, r) - 6, a, -9); lampe(c, a, y(a, 44, r) - 9.6, 0.6) })
    bloc(c, '#140c28', -160, -7, 320, 2.6); for (const x of [-r - 3, r - 3]) bloc(c, '#8d7392', x, 2, 6, 24); serie(32, (k) => lampe(c, -160 + k * 10, -10.6, 0.5)); c.restore()
    poly(c, '#2a1a33', -62, 3, -58, -7, 24, -7, 28, 3)
    const voile = (x: number, h: number, w: number, d: number) => { for (const [k, t] of [[1, '#fff3ee'], [0.62, '#d8b6cf']] as const) { c.fillStyle = t; c.beginPath(); c.moveTo(x, -7); c.quadraticCurveTo(x + d * w * 0.04, -h * 0.72, x + d * w, -h - 5); c.quadraticCurveTo(x + d * w * (1.08 - 0.3 * (1 - k)), -h * 0.45, x + d * w * (0.55 + 0.45 * k), -7); c.fill() } }
    voile(-54, 21, 17, 1); voile(-42, 33, 20, 1); voile(-26, 44, 22, 1); voile(18, 26, 17, -1); voile(-2, 17, 13, 1); serie(14, (k) => lampe(c, -56 + k * 5.8, -5, 0.6))
  },
}
const cappadoce: Lieu = {
  haut: '#1b1246', bas: '#a8506e', lueur: '#ffb27a', eau: '#ffdccc', calme: 0.2,
  loin(c, l) {
    relief(c, l, '#7a3f66', 8, 14, 34, 9)
    serie(15, (k) => {
      const x = -l * 0.95 + ((k * 0.618) % 1) * l * 1.9, y = -34 - hasard(k + 2) * 52, r = 4 + hasard(k + 31) * 5, t = [['#ff7a5c', '#ffd27a'], ['#ff7fa8', '#fff0c8'], ['#7fc8e8', '#ffe3a6'], ['#a58bff', '#ffb3cd'], ['#ffb14a', '#e2415c']][k % 5]
      const g = (d: number, couleur: string) => { c.fillStyle = couleur; c.beginPath(); c.moveTo(x, y + r * 1.5); c.bezierCurveTo(x - r * d * 0.5, y + r * 0.9, x - r * d, y + r * 0.5, x - r * d, y); c.arc(x, y, r * d, Math.PI, 0); c.bezierCurveTo(x + r * d, y + r * 0.5, x + r * d * 0.5, y + r * 0.9, x, y + r * 1.5); c.fill() }
      disque(c, t[0], x, y, r); g(1, t[0]); c.save(); c.scale(1, 1); for (const [d, q] of [[0.72, 1], [0.42, 0], [0.14, 1]]) { c.fillStyle = t[q]; c.beginPath(); c.ellipse(x, y + r * 0.2, r * d, r * 1.2, 0, 0, 7); c.fill() } c.restore()
      lampe(c, x, y + r * 1.62, 1, '#fff2c2'); bloc(c, '#3a1c2c', x - 1.3, y + r * 1.6 + 3.4, 2.6, 2)
    })
  },
  pres(c, l) {
    dunes(c, l, '#4a2340', 3, 7, 3)
    serie(Math.ceil(l / 9), (k) => { const x = -l + k * 18 + hasard(k + 6) * 9, h = 14 + hasard(k * 3 + 2) * 20, w = 4 + hasard(k + 12) * 4; c.fillStyle = '#6b344e'; c.beginPath(); c.moveTo(x - w * 1.4, 1); c.quadraticCurveTo(x - w * 0.5, -h * 0.5, x - w * 0.42, -h); c.lineTo(x + w * 0.42, -h); c.quadraticCurveTo(x + w * 0.5, -h * 0.5, x + w * 1.4, 1); c.fill(); poly(c, '#38182f', x - w * 0.72, -h + 1, x, -h - 8, x + w * 0.72, -h + 1); if (k % 2) { bloc(c, LUMIERE[k % 3], x - 0.8, -h * 0.4, 1.6, 2.6); bloc(c, LUMIERE[1], x + 0.4, -h * 0.64, 1.2, 1.8) } })
  },
}
const viaduc: Lieu = {
  haut: '#04121f', bas: '#14504f', lueur: '#5fb89a', eau: '#c4fff0', calme: 0.3,
  loin(c, l) { relief(c, l, '#0f3440', 14, 34, 44, 21); relief(c, l, '#0b2732', 4, 24, 36, 33) },
  pres(c, l) {
    const t = -40
    serie(Math.ceil(l / 30) * 2 + 1, (k) => {
      const x = (k - Math.ceil(l / 30)) * 62
      poly(c, '#8fb3b0', x - 2.4, 2, x - 1.3, t, x + 1.3, t, x + 2.4, 2); trait(c, '#cfeee4', 1.2, x, t, x, t - 34); lampe(c, x, t - 35, 1.1, '#ff8a7a')
      serie(9, (j) => { for (const d of [-1, 1]) trait(c, '#9fd6c8', 0.35, x, t - 32 + j * 2.4, x + d * (28 - j * 2.7), t) })
    })
    bloc(c, '#c2ddd6', -l, t + 2.4, l * 2, 2.6)
    serie(Math.ceil(l / 5), (k) => { const x = -l + k * 10 + hasard(k + 8) * 8; lampe(c, x, t - 1.2, 0.8, k % 2 ? '#fff6d8' : '#ff6a5c'); lampe(c, x + 1.9, t - 1.2, 0.8, k % 2 ? '#fff6d8' : '#ff6a5c') })
    foret(c, l, 13, 9, '#061a1f')
  },
}
const canyon: Lieu = {
  haut: '#0d0a2c', bas: '#7d2f3c', lueur: '#ff8a4a', eau: '#ffd6bc', calme: 0.2,
  loin(c, l) { for (const [x, w, h] of [[-88, 40, 30], [96, 46, 36], [-l * 0.92, 40, 26], [l * 0.95, 44, 30]]) poly(c, '#6a2a3c', x - w * 0.8, 0, x - w * 0.5, -h * 0.5, x - w * 0.42, -h, x + w * 0.42, -h, x + w * 0.5, -h * 0.5, x + w * 0.8, 0) },
  pres(c, l) {
    for (const [x, w, h, p] of [[-40, 21, 54, 1], [38, 24, 62, 0], [2, 9, 34, 0]]) {
      poly(c, '#8a3a3a', x - w * 1.3, 0, x - w * 0.62, -h * 0.42, x - w * 0.55, -h, x + w * 0.55, -h, x + w * 0.62, -h * 0.42, x + w * 1.3, 0); poly(c, '#571f33', x + w * 0.1, 0, x + w * 0.16, -h, x + w * 0.55, -h, x + w * 0.62, -h * 0.42, x + w * 1.3, 0)
      if (p) poly(c, '#8a3a3a', x - w * 0.95, -h * 0.3, x - w * 0.95, -h * 0.82, x - w * 0.76, -h * 0.82, x - w * 0.7, -h * 0.3)
      serie(5, (k) => trait(c, '#c0624a', 0.5, x - w * 0.55, -h * (0.5 + k * 0.1), x + w * 0.1, -h * (0.5 + k * 0.1)))
    }
    dunes(c, l, '#2b1024', 4, 5, 6); poly(c, '#160a1a', -26, 2, -3, -7.6, 3, -7.6, 26, 2); serie(5, (k) => { const y = 1 - k * 1.9; bloc(c, '#ffd27a', -0.9 + k * 0.1, y, 1.8 - k * 0.2, 1.1 - k * 0.12) })
    for (const x of [-70, 74, 122, -128]) { trait(c, '#160a1a', 2, x, 0, x, -15); trait(c, '#160a1a', 1.5, x, -6, x + 4, -6, x + 4, -11); trait(c, '#160a1a', 1.5, x, -8, x - 4, -8, x - 4, -12.6) }
    bloc(c, '#d9563f', -61, -5, 13, 4.6); bloc(c, '#ffe9cf', -61, -9.4, 13, 2.8); fenetres(c, -60.4, -9, 12, 3.4, 3.4, 1); disque(c, '#0d0610', -58, -5, 1.6); disque(c, '#0d0610', -51, -5, 1.6); lampe(c, -47.6, -6.8, 1, '#fff6d8')
  },
}
const athenes: Lieu = {
  haut: '#0c0a30', bas: '#4d2b78', lueur: '#b478d8', eau: '#dccaff', calme: 0.35,
  loin(c, l) { relief(c, l, '#2a1c52', 8, 22, 52, 41); serie(60, (k) => lampe(c, -l + hasard(k + 3) * l * 2, -2 - hasard(k + 90) * 9, 0.5)) },
  pres(c, l) {
    dunes(c, l, '#1a0f35', 3, 6, 9); poly(c, '#4a3366', -92, 2, -70, -13, -58, -27, -46, -33, 46, -33, 60, -26, 72, -12, 94, 2); poly(c, '#33224f', 10, 2, 22, -33, 46, -33, 60, -26, 72, -12, 94, 2)
    const x = -34, w = 68, b = -33
    bloc(c, '#c9a878', x - 3, b, w + 6, 2); bloc(c, '#e6c795', x - 1.5, b - 2, w + 3, 2); bloc(c, '#7a4b2a', x + 2, b - 4, w - 4, 20)
    serie(9, (k) => { const a = x + 1 + k * 7.8; bloc(c, '#ffe2ae', a, b - 4, 3.6, 20); bloc(c, '#c9945a', a + 2.4, b - 4, 1.2, 20); bloc(c, '#fff0cf', a - 0.6, b - 23, 4.8, 1.2) })
    bloc(c, '#f3d5a0', x - 1.5, b - 24, w + 3, 4.6); poly(c, '#e6c795', x - 3, b - 28.6, 0, b - 43, x + w + 3, b - 28.6); poly(c, '#a8743f', x + 6, b - 29.8, 0, b - 39.6, x + w - 6, b - 29.8)
    serie(16, (k) => { const a = -l + hasard(k + 60) * l * 2; if (Math.abs(a) > 66) { c.fillStyle = '#120a28'; c.beginPath(); c.ellipse(a, -9, 2, 10, 0, 0, 7); c.fill() } }); serie(Math.ceil(l / 9), (k) => { const a = -l + k * 18, h = 5 + hasard(k) * 5; bloc(c, '#5b4378', a, 1, 10, h); fenetres(c, a, 0, 10, h, 3.2, 0.7) })
  },
}
const japon: Lieu = {
  haut: '#120a2e', bas: '#7a2f5e', lueur: '#ff9a9a', eau: '#ffd6e4', calme: 0.2,
  loin(c, l) {
    c.fillStyle = '#4a2f6a'; c.beginPath(); c.moveTo(-120, 1); c.quadraticCurveTo(-44, -26, -13, -80); c.lineTo(-5, -78); c.lineTo(3, -80); c.lineTo(11, -78.6); c.quadraticCurveTo(46, -26, 122, 1); c.fill()
    c.fillStyle = '#f0e2f2'; c.beginPath(); c.moveTo(-28, -56.5); c.quadraticCurveTo(-18, -70, -13, -80); c.lineTo(-5, -78); c.lineTo(3, -80); c.lineTo(11, -78.6); c.quadraticCurveTo(18, -68, 27, -55); c.lineTo(19, -60); c.lineTo(13, -50); c.lineTo(6, -61); c.lineTo(-1, -48); c.lineTo(-8, -60); c.lineTo(-15, -51); c.lineTo(-20, -60); c.fill()
    dunes(c, l, '#331f4f', 3, 9, 2)
  },
  pres(c, l) {
    for (const [a, b] of [[-l, -88], [88, l]]) serie(Math.ceil((b - a) / 9), (k) => { const x = a + k * 9; bloc(c, '#2a1230', x + 3, 1, 1.4, 9); for (const [dx, dy, r, t] of [[0, -11, 6, '#8a3d68'], [6, -13, 6, '#b3557f'], [3, -17, 5, '#e58bb0']] as const) disque(c, t, x + dx, dy - hasard(k + a) * 4, r) })
    const x = -50; bloc(c, '#2a1230', x - 15, 1, 30, 4)
    serie(5, (k) => { const y = -3 - k * 11, w = 11 - k * 1.5; bloc(c, '#a8323f', x - w * 0.72, y, w * 1.44, 8); fenetres(c, x - w * 0.72, y, w * 1.44, 7.6, 3, 0.9); c.fillStyle = '#25122e'; c.beginPath(); c.moveTo(x - w - 5, y - 8.6); c.quadraticCurveTo(x - w * 0.6, y - 8.6, x - w * 0.42, y - 12.6); c.lineTo(x + w * 0.42, y - 12.6); c.quadraticCurveTo(x + w * 0.6, y - 8.6, x + w + 5, y - 8.6); c.lineTo(x + w, y - 6.8); c.lineTo(x - w, y - 6.8); c.fill(); lampe(c, x - w - 3.6, y - 6.4, 0.7); lampe(c, x + w + 3.6, y - 6.4, 0.7) }); trait(c, '#e8b45a', 1, x, -60, x, -74)
    const t = 34, r = '#e0453f'; for (const d of [-13, 13]) poly(c, r, t + d - 1.9, 5, t + d * 0.94 - 1.5, -34, t + d * 0.94 + 1.5, -34, t + d + 1.9, 5); bloc(c, r, t - 17, -22, 34, 3); bloc(c, r, t - 1.6, -24, 3.2, 8); c.fillStyle = r; c.beginPath(); c.moveTo(t - 23, -39); c.quadraticCurveTo(t, -32, t + 23, -39); c.lineTo(t + 21, -33.4); c.quadraticCurveTo(t, -28.6, t - 21, -33.4); c.fill(); c.fillStyle = '#25122e'; c.beginPath(); c.moveTo(t - 24.6, -42); c.quadraticCurveTo(t, -34.6, t + 24.6, -42); c.lineTo(t + 23, -38.6); c.quadraticCurveTo(t, -31.6, t - 23, -38.6); c.fill()
  },
}
const arctique: Lieu = {
  haut: '#030a1f', bas: '#133a5c', lueur: '#3fa58c', eau: '#d4f4ff', calme: 0.1, aurore: 1,
  loin(c, l) { relief(c, l, '#1b3a5e', 10, 40, 38, 17, '#9cc3e0'); relief(c, l, '#244b70', 3, 16, 26, 57, '#b5d6ec') },
  pres(c, l) {
    dunes(c, l, '#a9cbe6', 3, 6, 4); foret(c, l, 20, 3, '#0d2338', '#a9cbe6'); poly(c, '#c4e0f4', -60, 3, -30, -6, 34, -6, 66, 3)
    dome(c, '#e4f3ff', 2, -4, 19); c.save(); c.beginPath(); c.arc(2, -4, 19, Math.PI, 0); c.clip(); serie(4, (k) => { trait(c, '#9fc4e0', 0.6, -18, -8 - k * 4.8, 22, -8 - k * 4.8); serie(8, (j) => trait(c, '#9fc4e0', 0.6, -17 + j * 5.2 + (k % 2) * 2.6, -4 - k * 4.8, -17 + j * 5.2 + (k % 2) * 2.6, -8 - k * 4.8)) }); c.restore()
    dome(c, '#cfe6f7', 2, -4, 8.6); dome(c, '#ffb55c', 2, -4, 6.2); dome(c, '#ffe0a0', 2, -4, 3.8)
    sapin(c, -44, -1, 40, '#0f2b3c', '#d4ecfb'); sapin(c, 46, -1, 34, '#0f2b3c', '#d4ecfb'); serie(9, (k) => lampe(c, -44 + Math.sin(k * 2.2) * (9 - k * 0.8), -7 - k * 3.6, 1, ['#ff7a5c', '#ffd27a', '#8fd6ff'][k % 3])); lampe(c, -44, -42.6, 1.8, '#fff2c2')
  },
}

export const LIEUX = { ouverture: paris, usage: newYork, mois: alpes, entracte: jetee, heures: desert, cinema: venise, messaging: bretagne, vocal: sydney, emoji: cappadoce, virage: viaduc, route: canyon, trophees: athenes, serie: japon, voeux: arctique }
export type CleLieu = keyof typeof LIEUX
