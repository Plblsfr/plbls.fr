import { readFileSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const [officiel, ancien] = process.argv.slice(2)
if (!ancien) {
  console.error('usage : node scripts/virage/sens-radars.mjs <radars-officiels.csv> <radars-2018.csv>')
  process.exit(1)
}

const ECART_M = 30
const MEME_PLACE_M = 5
const TOURELLES = ['ETT', 'ETU']
const ECART_CAP = 60
const PROCHE_M = 2000
const HOMONYMES = 1.5
const CARDINAUX = { NORD: 0, EST: 90, SUD: 180, OUEST: 270 }
const SORTIE = fileURLToPath(new URL('../../api/escale/src/import/sens_radars.csv', import.meta.url))

const rad = (d) => (d * Math.PI) / 180
const vecteur = (a, b) => [(b.lon - a.lon) * Math.cos(rad(a.lat)) * 111195, (b.lat - a.lat) * 111195]
const distance = (a, b) => Math.hypot(...vecteur(a, b))
const cap = (a, b) => {
  const [x, y] = vecteur(a, b)
  return ((Math.atan2(x, y) * 180) / Math.PI + 360) % 360
}
const ecart = (a, b) => Math.abs(((a - b + 540) % 360) - 180)
const nom = (texte) =>
  texte
    .normalize('NFD')
    .replace(/\p{M}/gu, '')
    .toUpperCase()
    .replace(/[^A-Z0-9]+/g, ' ')
    .trim()
    .replace(/\bST\b/g, 'SAINT')
    .replace(/\bSTE\b/g, 'SAINTE')

const lignesOfficielles = readFileSync(officiel, 'latin1').trim().split(/\r?\n/).slice(1).map((l) => l.split(';'))
const actuels = lignesOfficielles.map(([numero, type, date, , lat, lon]) => {
  const [jour, mois, annee] = date.slice(0, 10).split('/')
  return { numero, remplacant: !TOURELLES.includes(type), date: `${annee}-${mois}-${jour}`, lat: Number(lat), lon: Number(lon) }
})
const anciens = readFileSync(ancien, 'utf8').trim().split(/\r?\n/).slice(1).map((l) => l.split(',')).map((c) => ({
  lat: Number(c[3]), lon: Number(c[4]), direction: nom(c[6]), date: c[8].slice(0, 10),
}))

const directions = new Map()
for (const r of actuels) {
  const memes = anciens.filter((a) => {
    if (Math.abs(a.lat - r.lat) > 0.01) return false
    const m = distance(a, r)
    return (a.date === r.date && m <= ECART_M) || (r.remplacant && m <= MEME_PLACE_M)
  })
  const trouvees = new Set(memes.map((a) => a.direction))
  const parties = [...trouvees][0]?.split(' VERS ')
  if (trouvees.size === 1 && parties.length === 2) directions.set(r, parties.map((p) => p.trim()))
}

const lieux = new Map()
const aChercher = [...new Set([...directions.values()].flat())].filter((n) => !(n in CARDINAUX))
async function chercher() {
  for (let n = aChercher.pop(); n; n = aChercher.pop()) {
    const url = `https://data.geopf.fr/geocodage/search?index=address&type=municipality&limit=20&q=${encodeURIComponent(n.toLowerCase())}`
    let reponse
    for (let essai = 0; !reponse?.ok && essai < 5; essai++) {
      if (essai) await new Promise((r) => setTimeout(r, 1000 * essai))
      reponse = await fetch(url).catch(() => null)
      if (reponse?.status === 400) break
    }
    if (!reponse?.ok && reponse?.status !== 400) throw new Error(`géocodage impossible : ${n}`)
    const { features = [] } = reponse.ok ? await reponse.json() : {}
    lieux.set(n, features.filter((f) => nom(f.properties.name) === n).map(({ geometry: { coordinates: [lon, lat] } }) => ({ lat, lon })))
  }
}
await Promise.all(Array.from({ length: 12 }, chercher))

function sens(radar, [de, vers]) {
  if (de in CARDINAUX && vers in CARDINAUX) return ecart(CARDINAUX[de], CARDINAUX[vers]) === 180 ? CARDINAUX[vers] : null
  const couples = (lieux.get(de) ?? [])
    .flatMap((a) => (lieux.get(vers) ?? []).map((b) => ({ a, b, cout: distance(a, radar) + distance(radar, b) })))
    .sort((x, y) => x.cout - y.cout)
  if (!couples.length) return null
  const { a, b, cout } = couples[0]
  const direction = cap(a, b)
  const coherent = [[a, radar], [radar, b]].every(([p, q]) => distance(p, q) < PROCHE_M || ecart(cap(p, q), direction) <= ECART_CAP)
  const douteux = couples.some((c) => c.cout < cout * HOMONYMES && ecart(cap(c.a, c.b), direction) > ECART_CAP)
  return distance(a, b) < PROCHE_M || !coherent || douteux ? null : Math.round(direction) % 360
}

const lignes = [...directions].map(([r, d]) => [r.numero, sens(r, d), r.lat, r.lon]).filter(([, s]) => s !== null).sort(([a], [b]) => (a < b ? -1 : 1))
writeFileSync(SORTIE, `${lignes.map((l) => l.join(';')).join('\n')}\n`)
console.log(`${actuels.length} radars, ${directions.size} avec une direction écrite, ${lignes.length} avec un sens retenu`)
