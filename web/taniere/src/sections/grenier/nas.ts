import { octets, pluriel } from '@plbls/ui-svelte'

export type NasMesure = {
  horodatage: string
  pi: { temperatureC: number | null; bridage: string | null; chargeCpu: number | null; ramUtiliseePct: number | null; uptimeS: number | null }
  disques: { nom: string; temperatureC: number | null; smartOk: boolean | null; secteursReallouees: number | null; secteursEnAttente: number | null }[]
  volume: { totalOctets: number | null; libreOctets: number | null; erreursBtrfs: number | null }
  onduleur: { etat: string | null; batteriePct: number | null; autonomieS: number | null }
}
export type NasReleve = { received_at: string | null; age: number | null; measurement: NasMesure | null }
export type NasPeriode = '24h' | '30d'
export type NasPoint = { at: string; pi: number | null; free: number | null; disks: Record<string, number | null> }
export type NasHistorique = { period: NasPeriode; step: number; points: NasPoint[] }

export type NasTon = 'ok' | 'attention' | 'danger'
export type NasCarte = { nom: string; valeur: string; ton: NasTon; raisons: string[]; details: string[]; courbe: NasCourbe | null }
type NasCourbe = { titre: string; lire: (p: NasPoint) => number | null; formater: (v: number) => string; seuil?: number; etendueMin: number }

export const SILENCE_S = 300
export const SEUILS = { pi: 70, disque: 45, disqueRouge: 50, volumePct: 85 }

const GRAVITE: NasTon[] = ['ok', 'attention', 'danger']
export const pire = (tons: NasTon[]): NasTon => GRAVITE[Math.max(0, ...tons.map((t) => GRAVITE.indexOf(t)))]

const nombre = (n: number, decimales = 1) => n.toLocaleString('fr-FR', { maximumFractionDigits: decimales })
export const degres = (t: number) => `${nombre(t)} °C`
export const place = (o: number) => (o >= 1e12 ? `${nombre(o / 1e12, 2)} To` : octets(o, 1000))

export function temps(s: number): string {
  const m = Math.floor(s / 60)
  if (m < 60) return `${m} min`
  const h = Math.floor(m / 60)
  return h < 48 ? `${h} h ${String(m % 60).padStart(2, '0')}` : `${Math.floor(h / 24)} jours`
}

type Constat = [NasTon, string] | false
function carte(nom: string, valeur: string | null, lues: unknown[], constats: Constat[], details: (string | false)[], courbe: NasCourbe | null = null): NasCarte {
  const vus = constats.filter((c) => c !== false)
  if (lues.includes(null)) vus.push(['attention', 'Une valeur est illisible'])
  vus.sort((a, b) => GRAVITE.indexOf(b[0]) - GRAVITE.indexOf(a[0]))
  return { nom, valeur: valeur ?? 'Illisible', ton: pire(vus.map(([t]) => t)), raisons: vus.map(([, r]) => r), details: details.filter((d) => d !== false), courbe }
}

export function cartes(m: NasMesure): NasCarte[] {
  const { pi, volume, onduleur } = m
  const bridage = pi.bridage === null ? 0 : Number.parseInt(pi.bridage, 16)
  const plein = volume.totalOctets && volume.libreOctets !== null ? (1 - volume.libreOctets / volume.totalOctets) * 100 : null
  const etats = onduleur.etat?.trim().split(/\s+/) ?? []
  return [
    carte('Raspberry Pi', pi.temperatureC === null ? null : degres(pi.temperatureC), Object.values(pi), [
      pi.temperatureC !== null && pi.temperatureC >= SEUILS.pi && ['attention', `${SEUILS.pi} °C ou plus`],
      (bridage & 0xf) !== 0 && ['attention', 'Bridée ou sous-alimentée en ce moment'],
    ], [
      pi.chargeCpu !== null && `Charge ${nombre(pi.chargeCpu, 2)}`,
      pi.ramUtiliseePct !== null && `Mémoire ${nombre(pi.ramUtiliseePct, 0)} %`,
      pi.uptimeS !== null && `Allumée depuis ${temps(pi.uptimeS)}`,
      (bridage & 0xf) === 0 && bridage !== 0 && 'Bridée ou sous-alimentée depuis son démarrage, plus maintenant',
    ], { titre: 'Température de la Raspberry Pi', lire: (p) => p.pi, formater: degres, seuil: SEUILS.pi, etendueMin: 5 }),
    ...m.disques.map((d) => carte(`Disque ${d.nom}`, d.temperatureC === null ? null : degres(d.temperatureC), Object.values(d), [
      d.temperatureC !== null && d.temperatureC >= SEUILS.disqueRouge ? ['danger', `${SEUILS.disqueRouge} °C ou plus`] : d.temperatureC !== null && d.temperatureC >= SEUILS.disque && ['attention', `${SEUILS.disque} °C ou plus`],
      d.smartOk === false && ['danger', 'SMART annonce une panne'],
      !!d.secteursReallouees && ['attention', pluriel(d.secteursReallouees, 'secteur réalloué', 'secteurs réalloués')],
      !!d.secteursEnAttente && ['attention', pluriel(d.secteursEnAttente, 'secteur en attente', 'secteurs en attente')],
    ], [d.smartOk === true && 'SMART correct', d.secteursReallouees === 0 && d.secteursEnAttente === 0 && 'Aucun secteur abîmé'], { titre: `Température du disque ${d.nom}`, lire: (p) => p.disks[d.nom] ?? null, formater: degres, seuil: SEUILS.disque, etendueMin: 5 })),
    carte('Volume', volume.libreOctets === null ? null : `${place(volume.libreOctets)} libres`, Object.values(volume), [
      !!volume.erreursBtrfs && ['danger', pluriel(volume.erreursBtrfs, 'erreur btrfs', 'erreurs btrfs')],
      plein !== null && plein > SEUILS.volumePct && ['attention', `Plein à plus de ${SEUILS.volumePct} %`],
    ], [plein !== null && volume.totalOctets !== null && `${nombre(plein)} % utilisés sur ${place(volume.totalOctets)}`, volume.erreursBtrfs === 0 && 'Aucune erreur btrfs'], { titre: 'Place libre', lire: (p) => p.free, formater: place, etendueMin: 1e11 }),
    carte('Onduleur', onduleur.etat === null ? null : onduleur.etat === 'OL' ? 'Sur secteur' : etats.includes('OL') ? `Sur secteur (${onduleur.etat})` : etats.includes('OB') ? 'Sur batterie' : onduleur.etat, Object.values(onduleur), [
      onduleur.etat !== null && onduleur.etat !== 'OL' && (etats.includes('OL') ? ['attention', `État ${onduleur.etat}`] : ['danger', `État ${onduleur.etat}`]),
    ], [
      onduleur.batteriePct !== null && `Batterie ${nombre(onduleur.batteriePct, 0)} %`,
      onduleur.autonomieS !== null && `Autonomie ${temps(onduleur.autonomieS)}`,
    ]),
  ]
}

export function titre(liste: NasCarte[]): string {
  const mal = liste.filter((c) => c.ton !== 'ok')
  if (!mal.length) return 'Tout va bien'
  return `${pluriel(mal.length, 'point', 'points')} à ${mal.some((c) => c.ton === 'danger') ? 'régler' : 'surveiller'}`
}
