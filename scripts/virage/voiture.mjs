import { writeFileSync } from 'node:fs'

const MATIERES = {
  carrosserie: [208, 104, 138],
  noir: [38, 34, 31],
  vitre: [52, 60, 74],
  pneu: [30, 28, 27],
  jante: [196, 192, 188],
  feu: [214, 32, 40],
  phare: [250, 246, 226],
  plaque: [244, 240, 232],
}
const ARETE_VIVE = Math.cos((42 * Math.PI) / 180)

const triangles = []
const facette = (matiere, a, b, c) => triangles.push({ matiere, points: [a, b, c] })
const carre = (matiere, a, b, c, d) => {
  facette(matiere, a, b, c)
  facette(matiere, a, c, d)
}
const melange = (a, b, t) => a + (b - a) * t

function relier(anneaux, matiere) {
  for (let i = 0; i + 1 < anneaux.length; i++) {
    const [a, b] = [anneaux[i], anneaux[i + 1]]
    for (let j = 0; j < a.length; j++) {
      const k = (j + 1) % a.length
      carre(matiere(i, j), a[j], a[k], b[k], b[j])
    }
  }
}

function fermer(anneau, matiere) {
  const centre = [0, 1, 2].map((axe) => anneau.reduce((somme, p) => somme + p[axe], 0) / anneau.length)
  anneau.forEach((p, i) => facette(matiere, centre, p, anneau[(i + 1) % anneau.length]))
}

function boite(matiere, [x, y, z], [l, h, p]) {
  const s = (i, j, k) => [x + (i * l) / 2, y + (j * h) / 2, z + (k * p) / 2]
  carre(matiere, s(-1, -1, 1), s(1, -1, 1), s(1, 1, 1), s(-1, 1, 1))
  carre(matiere, s(1, -1, -1), s(-1, -1, -1), s(-1, 1, -1), s(1, 1, -1))
  carre(matiere, s(1, -1, 1), s(1, -1, -1), s(1, 1, -1), s(1, 1, 1))
  carre(matiere, s(-1, -1, -1), s(-1, -1, 1), s(-1, 1, 1), s(-1, 1, -1))
  carre(matiere, s(-1, 1, 1), s(1, 1, 1), s(1, 1, -1), s(-1, 1, -1))
  carre(matiere, s(-1, -1, -1), s(1, -1, -1), s(1, -1, 1), s(-1, -1, 1))
}

function disque(x, y, z, rayon, n = 28) {
  return Array.from({ length: n }, (_, i) => {
    const angle = (i / n) * 2 * Math.PI
    return [x, y + rayon * Math.sin(angle), z + rayon * Math.cos(angle)]
  })
}

const PROFIL = [
  [-2.1, 0.7, 0.42, 0.74],
  [-2.06, 0.8, 0.3, 0.88],
  [-1.9, 0.87, 0.24, 0.95],
  [-1.3, 0.91, 0.22, 0.97],
  [-0.4, 0.92, 0.2, 0.95],
  [0.6, 0.91, 0.2, 0.92],
  [1.3, 0.89, 0.22, 0.85],
  [1.8, 0.83, 0.24, 0.74],
  [2.03, 0.72, 0.3, 0.63],
  [2.1, 0.58, 0.4, 0.54],
]

const caisse = PROFIL.map(([z, l, bas, haut]) => {
  const cote = [[0.8, 0], [0.97, 0.14], [1, 0.5], [0.97, 0.76], [0.88, 0.93], [0.7, 1], [0.35, 1.03]]
  const droite = cote.map(([x, h]) => [x * l, melange(bas, haut, h), z])
  return [...droite, ...droite.map(([x, y]) => [-x, y, z]).reverse()]
})
relier(caisse, (_, j) => (j === 0 || j === 12 || j === 13 ? 'noir' : 'carrosserie'))
fermer(caisse[0], 'carrosserie')
fermer(caisse.at(-1), 'carrosserie')

const N = 96
function ceinture(l, arriere, avant, y, pointu, bombe = 0) {
  const fin = Array.from({ length: 1440 }, (_, i) => {
    const angle = (i / 1440) * 2 * Math.PI
    const [c, s] = [Math.cos(angle), Math.sin(angle)].map((v) => Math.sign(v) * Math.abs(v) ** pointu)
    return [c * l, y - bombe * s * s, melange(arriere, avant, (s + 1) / 2)]
  })
  const longueurs = [0]
  fin.forEach((p, i) => longueurs.push(longueurs[i] + Math.hypot(...p.map((v, axe) => v - fin[(i + 1) % fin.length][axe]))))
  return Array.from({ length: N }, (_, i) => fin[longueurs.findIndex((d) => d >= (i / N) * longueurs.at(-1) - 1e-9) % fin.length])
}
const bas = ceinture(0.83, -1.72, 1.02, 0.9, 0.3)
const milieu = ceinture(0.77, -1.5, 0.62, 1.17, 0.32)
const haut = ceinture(0.66, -1.18, 0.16, 1.42, 0.36, 0.02)
const montant = (j) => {
  const [a, b] = [bas[j], bas[(j + 1) % N]]
  const [dx, dz] = [Math.abs(a[0] - b[0]), Math.abs(a[2] - b[2])]
  return Math.min(dx, dz) > 0.35 * Math.max(dx, dz)
}
relier([bas, milieu, haut], (_, j) => (montant(j) ? 'carrosserie' : 'vitre'))
const toit = [[0.93, 1.455], [0.75, 1.475], [0.4, 1.485]].map(([t, y]) => ceinture(0.66 * t, -0.51 - 0.67 * t, -0.51 + 0.67 * t, y, 0.36, 0.02 * t))
relier([haut, ...toit], () => 'carrosserie')
fermer(toit.at(-1), 'carrosserie')

for (const cote of [-1, 1]) {
  for (const z of [-1.28, 1.3]) {
    const passage = disque(cote * 0.9, 0.36, z, 0.41)
    relier([disque(cote * 0.7, 0.36, z, 0.41), passage], () => 'noir')
    fermer(passage, 'noir')
    const pneu = [[0.72, 0.34], [0.9, 0.34], [0.93, 0.31], [0.935, 0.23]].map(([x, r]) => disque(cote * x, 0.34, z, r))
    relier(pneu, () => 'pneu')
    fermer(pneu.at(-1), 'jante')
    fermer(disque(cote * 0.94, 0.34, z, 0.07), 'noir')
  }
  boite('feu', [cote * 0.55, 0.76, -2.07], [0.36, 0.13, 0.1])
  boite('phare', [cote * 0.52, 0.56, 2.05], [0.3, 0.1, 0.1])
  boite('carrosserie', [cote * 0.89, 0.98, 0.7], [0.2, 0.13, 0.12])
}
boite('noir', [0, 0.4, -2.08], [1.2, 0.14, 0.08])
boite('plaque', [0, 0.6, -2.1], [0.46, 0.11, 0.03])
boite('noir', [0, 0.43, 2.09], [0.8, 0.12, 0.05])

const moins = (a, b) => a.map((v, i) => v - b[i])
const produit = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
const scalaire = (a, b) => a.reduce((somme, v, i) => somme + v * b[i], 0)
const unite = (a) => a.map((v) => v / (Math.hypot(...a) || 1))
const cle = (p) => p.map((v) => Math.round(v * 1e4)).join()

const pleins = triangles.filter(({ points: [a, b, c] }) => Math.hypot(...produit(moins(b, a), moins(c, a))) > 1e-9)
const voisins = new Map()
for (const t of pleins) {
  const [a, b, c] = t.points
  t.normale = unite(produit(moins(b, a), moins(c, a)))
  for (const p of t.points) voisins.set(cle(p), [...(voisins.get(cle(p)) ?? []), t])
}

const morceaux = []
const accessors = []
const bufferViews = []
let taille = 0
function ajouter(tableau, type, componentType, target, extra = {}) {
  const octets = Buffer.from(tableau.buffer)
  const marge = Buffer.alloc((4 - (octets.length % 4)) % 4)
  bufferViews.push({ buffer: 0, byteOffset: taille, byteLength: octets.length, target })
  accessors.push({ bufferView: bufferViews.length - 1, componentType, count: tableau.length / (type === 'VEC3' ? 3 : 1), type, ...extra })
  morceaux.push(octets, marge)
  taille += octets.length + marge.length
  return accessors.length - 1
}

const noms = Object.keys(MATIERES)
const primitives = noms.map((nom, material) => {
  const [positions, normales, indices, connus] = [[], [], [], new Map()]
  for (const t of pleins.filter((t) => t.matiere === nom)) {
    for (const p of t.points) {
      const proches = voisins.get(cle(p)).filter((v) => Math.abs(scalaire(v.normale, t.normale)) > ARETE_VIVE)
      const normale = unite(proches.reduce((n, v) => n.map((x, i) => x + v.normale[i] * Math.sign(scalaire(v.normale, t.normale))), [0, 0, 0]))
      const sommet = `${cle(p)}/${cle(normale)}`
      if (!connus.has(sommet)) {
        connus.set(sommet, positions.length / 3)
        positions.push(...p)
        normales.push(...normale)
      }
      indices.push(connus.get(sommet))
    }
  }
  const bornes = (f) => [0, 1, 2].map((axe) => Math.fround(f(...positions.filter((_, i) => i % 3 === axe))))
  return {
    attributes: {
      POSITION: ajouter(new Float32Array(positions), 'VEC3', 5126, 34962, { min: bornes(Math.min), max: bornes(Math.max) }),
      NORMAL: ajouter(new Float32Array(normales), 'VEC3', 5126, 34962),
    },
    indices: ajouter(new Uint16Array(indices), 'SCALAR', 5123, 34963),
    material,
  }
})

const lineaire = (v) => (v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4)
const gltf = {
  asset: { version: '2.0', generator: 'scripts/virage/voiture.mjs' },
  scene: 0,
  scenes: [{ nodes: [0] }],
  nodes: [{ mesh: 0, name: 'voiture' }],
  meshes: [{ primitives }],
  materials: noms.map((name) => ({ name, pbrMetallicRoughness: { baseColorFactor: [...MATIERES[name].map(lineaire), 1] } })),
  accessors,
  bufferViews,
  buffers: [{ byteLength: taille }],
}
const texte = JSON.stringify(gltf)
const json = Buffer.from(texte.padEnd(Math.ceil(texte.length / 4) * 4))
const binaire = Buffer.concat(morceaux)
const entier = (...valeurs) => Buffer.from(new Uint32Array(valeurs).buffer)
writeFileSync(
  new URL('../../apps/virage/android/app/src/main/assets/voiture.glb', import.meta.url),
  Buffer.concat([
    entier(0x46546c67, 2, 28 + json.length + binaire.length),
    entier(json.length, 0x4e4f534a),
    json,
    entier(binaire.length, 0x004e4942),
    binaire,
  ]),
)
console.log(`${pleins.length} triangles, ${28 + json.length + binaire.length} octets`)
