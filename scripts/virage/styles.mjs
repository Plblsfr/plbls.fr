import { readFileSync, writeFileSync } from 'node:fs'
import { stripTypeScriptTypes } from 'node:module'
import { fileURLToPath } from 'node:url'

const racine = new URL('../../', import.meta.url)
const lire = (chemin) => readFileSync(new URL(chemin, racine), 'utf8')

const module = stripTypeScriptTypes(lire('web/estompe/src/sections/escale/style-ign.ts')).replace('import.meta.env.BASE_URL', 'undefined')
const { styleIgn } = await import(`data:text/javascript,${encodeURIComponent(module)}`)

const INUTILES_EN_VOITURE = /^(oro_|toponyme_oro|parcellaire|toponyme_parcellaire|bati_(lin|ponc|zai)|toponyme_(bati|limite|ocs|hydro)_ponc|toponyme_ocs|toponyme_routier_borne|hydro_ponc|routier_(ponc|chemin))/

const PALETTES = {
  jour: {
    fond: '#f7f3ee',
    vert: '#dbe6cf',
    eau: '#bfdbe6',
    bati: '#ebe4dc',
    bord: '#d3c8bd',
    rue: '#fffdfb',
    route: '#fffdfb',
    nationale: '#e2dce8',
    autoroute: '#c9bfd6',
    rail: '#cfc5bb',
    limite: '#a9a097',
    texte: '#16130f',
    texteEau: '#2f5d8a',
    halo: '#fffdfb',
  },
  nuit: {
    fond: '#2b2840',
    vert: '#2c3d47',
    eau: '#1f4a68',
    bati: '#332f4b',
    bord: '#1d1a2e',
    rue: '#5a5580',
    route: '#7670a0',
    nationale: '#8f88bb',
    autoroute: '#a9a2d6',
    rail: '#474265',
    limite: '#7a7599',
    texte: '#f4f0fa',
    texteEau: '#9cc6ec',
    halo: '#1d1a2e',
  },
}

function couleurDeLigne(palette, source, nom) {
  if (source.startsWith('hydro')) return palette.eau
  if (source.startsWith('ferre')) return palette.rail
  if (source.startsWith('limite')) return palette.limite
  if (!source.startsWith('routier')) return palette.bati
  if (nom.includes('exterieur')) return palette.bord
  if (nom.includes('autoroute')) return palette.autoroute
  if (nom.includes('principale')) return palette.nationale
  if (nom.includes('regionale') || nom.includes('liaison')) return palette.route
  return palette.rue
}

function couleurDeSurface(palette, source) {
  if (source === 'fond_opaque') return palette.fond
  if (source.startsWith('hydro')) return palette.eau
  if (source === 'ocs_vegetation_surf') return palette.vert
  if (source === 'routier_surf') return palette.rue
  return palette.bati
}

function colorer(style, palette) {
  for (const { id, type, paint, 'source-layer': source } of style.layers) {
    const nom = id.toLowerCase().normalize('NFD').replace(/\p{M}/gu, '')
    if (type === 'line') paint['line-color'] = couleurDeLigne(palette, source, nom)
    if (type === 'fill') {
      delete paint['fill-outline-color']
      paint['fill-color'] = couleurDeSurface(palette, source)
    }
    if (type === 'symbol' && !/numero de route - (autoroute|nationale)/.test(nom)) {
      paint['text-color'] = source.includes('hydro') ? palette.texteEau : palette.texte
      paint['text-halo-color'] = palette.halo
    }
  }
  return style
}

const base = JSON.parse(lire('web/estompe/public/voyages/plan-ign.json'))
base.layers = base.layers.filter((couche) => !INUTILES_EN_VOITURE.test(couche['source-layer']) && !/^limite (admin|zone naturelle)/.test(couche.id))

function nomsDeVillesLisibles(style) {
  for (const couche of style.layers) if (couche['source-layer'] === 'toponyme_localite_ponc') delete couche.paint['text-opacity']
  return style
}

for (const [nom, palette] of Object.entries(PALETTES)) {
  const style = colorer(styleIgn(base, 'clair'), palette)
  nomsDeVillesLisibles(style)
  const fond = style.layers.find((couche) => couche.id === 'bckgrd').paint['fill-color']
  style.layers.unshift({ id: 'fond-sans-reseau', type: 'background', paint: { 'background-color': fond } })
  const sortie = new URL(`apps/virage/android/app/src/main/assets/virage-${nom}.json`, racine)
  writeFileSync(sortie, `${JSON.stringify(style)}\n`)
  console.log(fileURLToPath(sortie))
}
