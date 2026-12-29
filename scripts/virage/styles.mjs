import { readFileSync, writeFileSync } from 'node:fs'
import { stripTypeScriptTypes } from 'node:module'
import { fileURLToPath } from 'node:url'

const racine = new URL('../../', import.meta.url)
const lire = (chemin) => readFileSync(new URL(chemin, racine), 'utf8')

const module = stripTypeScriptTypes(lire('web/estompe/src/socle/carte/style-ign.ts')).replace('import.meta.env.BASE_URL', 'undefined').replace(/^import \{ config \}.*$/m, "const config = { geopfUrl: 'geopf:/' }")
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
    texteRue: '#3d3833',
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
    texteRue: '#d9d5ea',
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

function couleurDeTexte(palette, source) {
  if (source.includes('hydro')) return palette.texteEau
  return source.includes('odonyme') ? palette.texteRue : palette.texte
}

function colorer(style, palette) {
  for (const { id, type, paint, 'source-layer': source } of style.layers) {
    const nom = id.toLowerCase().normalize('NFD').replace(/\p{M}/gu, '')
    if (type === 'line') paint['line-color'] = couleurDeLigne(palette, source, nom)
    if (type === 'fill') {
      delete paint['fill-outline-color']
      paint['fill-color'] = couleurDeSurface(palette, source)
    }
    if (type === 'symbol') {
      paint['text-color'] = couleurDeTexte(palette, source)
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

function nomsDeRoutesLisibles(style) {
  style.glyphs = 'asset://polices/{fontstack}/{range}.pbf'
  for (const { id, type, layout, paint, 'source-layer': source } of style.layers) {
    if (type !== 'symbol') continue
    layout['text-font'] = [/hydro|odonyme/.test(source) ? 'InstrumentSans-Medium' : 'InstrumentSans-SemiBold']
    layout['text-letter-spacing'] = 0.02
    if (layout['symbol-placement'] === 'line') {
      layout['text-pitch-alignment'] = 'viewport'
      layout['text-offset'] ??= [0, 0.1]
    }
    if (source === 'toponyme_routier_odonyme_lin') {
      Object.assign(layout, { 'text-field': ['get', 'nom_desabrege'], 'text-size': 11, 'text-letter-spacing': 0.06, 'text-max-angle': 20, 'symbol-spacing': 220 })
    }
    if (source === 'toponyme_routier_numero_lin') {
      const jaune = id.endsWith('départementale')
      delete layout['icon-size']
      Object.assign(layout, { 'icon-image': jaune ? 'cartouche-jaune' : 'cartouche-rouge', 'icon-text-fit': 'both', 'icon-text-fit-padding': [1.1, 0, -1.1, 0], 'icon-rotation-alignment': 'viewport', 'text-size': 12 })
      paint['text-color'] = jaune ? '#16130f' : '#ffffff'
      for (const cle of ['icon-color', 'text-halo-color', 'text-halo-width']) delete paint[cle]
    }
  }
  return style
}

for (const [nom, palette] of Object.entries(PALETTES)) {
  const style = colorer(styleIgn(base, 'clair'), palette)
  nomsDeVillesLisibles(style)
  nomsDeRoutesLisibles(style)
  const fond = style.layers.find((couche) => couche.id === 'bckgrd').paint['fill-color']
  style.layers.unshift({ id: 'fond-sans-reseau', type: 'background', paint: { 'background-color': fond } })
  const sortie = new URL(`apps/virage/android/app/src/main/assets/virage-${nom}.json`, racine)
  writeFileSync(sortie, `${JSON.stringify(style)}\n`)
  console.log(fileURLToPath(sortie))
}
