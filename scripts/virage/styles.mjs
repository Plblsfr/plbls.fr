import { readFileSync, writeFileSync } from 'node:fs'
import { stripTypeScriptTypes } from 'node:module'
import { fileURLToPath } from 'node:url'

const racine = new URL('../../', import.meta.url)
const lire = (chemin) => readFileSync(new URL(chemin, racine), 'utf8')

const module = stripTypeScriptTypes(lire('web/estompe/src/sections/escale/style-ign.ts')).replace('import.meta.env.BASE_URL', 'undefined')
const { styleIgn } = await import(`data:text/javascript,${encodeURIComponent(module)}`)

const INUTILES_EN_VOITURE = /^(oro_|toponyme_oro|parcellaire|toponyme_parcellaire|bati_(lin|ponc|zai)|toponyme_(bati|limite|ocs|hydro)_ponc|toponyme_ocs|toponyme_routier_borne|hydro_ponc|routier_(ponc|chemin))/

const NUIT = {
  fond: '#1d2838',
  vert: '#1f3b38',
  eau: '#0f4468',
  bati: '#2a374a',
  bord: '#141c28',
  rue: '#46566e',
  route: '#6b7f9d',
  nationale: '#a39a6c',
  autoroute: '#d08f45',
  rail: '#3b475a',
  limite: '#5b6a80',
  texte: '#e6ecf5',
  texteEau: '#8fc4ea',
}

function couleurDeLigne(source, nom) {
  if (source.startsWith('hydro')) return NUIT.eau
  if (source.startsWith('ferre')) return NUIT.rail
  if (source.startsWith('limite')) return NUIT.limite
  if (!source.startsWith('routier')) return NUIT.bati
  if (nom.includes('exterieur')) return NUIT.bord
  if (nom.includes('autoroute')) return NUIT.autoroute
  if (nom.includes('principale')) return NUIT.nationale
  if (nom.includes('regionale') || nom.includes('liaison')) return NUIT.route
  return NUIT.rue
}

function couleurDeSurface(source) {
  if (source === 'fond_opaque') return NUIT.fond
  if (source.startsWith('hydro')) return NUIT.eau
  if (source === 'ocs_vegetation_surf') return NUIT.vert
  if (source === 'routier_surf') return NUIT.rue
  return NUIT.bati
}

function deNuit(style) {
  for (const { id, type, paint, 'source-layer': source } of style.layers) {
    const nom = id.toLowerCase().normalize('NFD').replace(/\p{M}/gu, '')
    if (type === 'line') paint['line-color'] = couleurDeLigne(source, nom)
    if (type === 'fill') {
      delete paint['fill-outline-color']
      paint['fill-color'] = couleurDeSurface(source)
    }
    if (type === 'symbol' && !/numero de route - (autoroute|nationale)/.test(nom)) {
      paint['text-color'] = source.includes('hydro') ? NUIT.texteEau : NUIT.texte
      paint['text-halo-color'] = NUIT.bord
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

for (const [nom, style] of [['jour', styleIgn(base, 'clair')], ['nuit', deNuit(styleIgn(base, 'clair'))]]) {
  nomsDeVillesLisibles(style)
  const fond = style.layers.find((couche) => couche.id === 'bckgrd').paint['fill-color']
  style.layers.unshift({ id: 'fond-sans-reseau', type: 'background', paint: { 'background-color': fond } })
  const sortie = new URL(`apps/virage/android/app/src/main/assets/virage-${nom}.json`, racine)
  writeFileSync(sortie, `${JSON.stringify(style)}\n`)
  console.log(fileURLToPath(sortie))
}
