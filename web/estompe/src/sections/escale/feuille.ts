import type { Carburant, Etape, Jour, RaisonNuit, StatutPeage, Voyage, VoyagePartage } from './api'
import { dateLongue, duree, euros, heure, jourCourt, km, periode, prixLitre } from './formats'

export type Genre = 'depart' | 'arret' | 'passage' | 'pause' | 'plein' | 'nuit' | 'arrivee'
export interface LigneFeuille { instant: string; heure: string; genre: Genre; titre: string; detail: string }
export interface JourFeuille { index: number; titre: string; resume: string; lignes: LigneFeuille[]; total: string; hotelASaisir: boolean }
export interface Feuille { titre: string; periode: string; vehicule: string; jours: JourFeuille[]; couts: { label: string; valeur: string }[]; credits: string }

export const CARBURANTS: Record<Carburant, string> = { gazole: 'Gazole', sp95: 'SP95', sp98: 'SP98', e10: 'SP95-E10', e85: 'E85', gplc: 'GPLc' }
export const STATUTS_PEAGE: Record<StatutPeage, string> = { exact: 'exact', estime: 'estimé', aucun: 'aucun', manuel: 'saisi' }
export const CREDITS = 'Fond © IGN – Plan IGN · itinéraire Valhalla, données © contributeurs OpenStreetMap · prix des carburants : data.economie.gouv.fr · hébergements : DATAtourisme'

export function raisonNuit(raison: RaisonNuit, etape?: Pick<Etape, 'nuit'>): string {
  const r = etape?.nuit
  if (raison === 'heure_limite') return r?.heure_limite ? `l’heure limite ${r.heure_limite}` : 'l’heure limite'
  if (raison === 'duree_conduite') return r?.conduite_max_min ? `${duree(r.conduite_max_min * 60)} de route` : 'la durée de conduite'
  if (raison === 'distance') return r?.distance_max_km ? `${r.distance_max_km} km` : 'la distance'
  if (raison === 'point_manuel') return 'ton point'
  if (raison === 'fixee') return 'le lieu choisi'
  return 'la fin du trajet'
}

export const avecCarburant = (j: Pick<Jour, 'carburant'>) => !!j.carburant && j.carburant.source !== 'aucune'
export const total = (cents: number, sansMention = false, complet = true) => (complet || sansMention ? euros(cents) : `${euros(cents)}, hors carburant`)

export const peageTexte = (j: Jour) => (j.peage.statut === 'aucun' ? 'sans péage' : `péage ${euros(j.peage.montant_cents)} (${STATUTS_PEAGE[j.peage.statut]})`)

function heureAuKm(j: Jour, kmVoulu: number): string {
  const reperes = [
    { km: 0, t: Date.parse(j.depart.heure) },
    ...j.passages.map((p) => ({ km: p.km, t: Date.parse(p.depart) })),
    ...j.pauses.map((p) => ({ km: p.km, t: Date.parse(p.fin) })),
    { km: j.distance_m / 1000, t: Date.parse(j.arrivee.heure) },
  ].sort((a, b) => a.km - b.km)
  let avant = reperes[0]
  for (const r of reperes) {
    if (r.km >= kmVoulu) {
      const t = r.km === avant.km ? r.t : avant.t + ((kmVoulu - avant.km) / (r.km - avant.km)) * (r.t - avant.t)
      return new Date(Math.round(t / 60000) * 60000).toISOString()
    }
    avant = r
  }
  return j.arrivee.heure
}

export function lignesDuJour(v: Pick<Voyage, 'etapes'>, j: Jour, dernier: boolean): LigneFeuille[] {
  const routes = j.grandes_routes.length ? ` · ${j.grandes_routes.join(', ')}` : ''
  const lignes: LigneFeuille[] = [{ instant: j.depart.heure, heure: heure(j.depart.heure), genre: 'depart', titre: j.depart.nom, detail: `${j.index ? 'Départ du jour' : 'Départ'}${routes}` }]
  for (const p of j.passages) {
    const etape = v.etapes.find((e) => e.id === p.etape_id)
    const detail = p.type === 'arret' ? `Arrêt · ${duree(Math.max(0, Date.parse(p.depart) - Date.parse(p.arrivee)) / 1000)}` : 'Point de passage'
    lignes.push({ instant: p.arrivee, heure: heure(p.arrivee), genre: p.type, titre: p.nom || etape?.nom || 'Étape', detail: `${detail} · km ${Math.round(p.km)}` })
  }
  for (const p of j.pauses) lignes.push({ instant: p.debut, heure: heure(p.debut), genre: 'pause', titre: `Pause ${duree((Date.parse(p.fin) - Date.parse(p.debut)) / 1000)}`, detail: `km ${Math.round(p.km)}` })
  for (const p of j.pleins) {
    const instant = heureAuKm(j, p.km)
    const prix = p.prix_litre_mil ? `${prixLitre(p.prix_litre_mil)} · ` : ''
    lignes.push({ instant, heure: heure(instant), genre: 'plein', titre: 'Plein conseillé', detail: p.station_id ? `${prix}${[p.adresse, p.ville].filter(Boolean).join(', ')} · km ${Math.round(p.km)}` : `Aucune station repérée vers le km ${Math.round(p.km)}` })
  }
  if (j.nuit) {
    const etape = v.etapes.find((e) => e.id === j.nuit?.etape_id)
    const h = j.nuit.hebergement
    const prix = j.hotel?.prix_nuit_cents != null ? ` · ${euros(j.hotel.prix_nuit_cents)} la nuit` : ''
    lignes.push({ instant: j.nuit.heure, heure: heure(j.nuit.heure), genre: 'nuit', titre: `Nuit · ${h?.nom || (j.nuit.fixee ? j.arrivee.nom : j.arrivee.nom ? `dormir vers ${j.arrivee.nom}` : 'à choisir')}`, detail: `${j.arrivee.nom ? `${j.arrivee.nom} · ` : ''}arrêt fixé par ${raisonNuit(j.nuit.raison, etape)}${prix} · ${peageTexte(j)}` })
  } else {
    lignes.push({ instant: j.arrivee.heure, heure: heure(j.arrivee.heure), genre: 'arrivee', titre: j.arrivee.nom, detail: `${dernier ? 'Arrivée' : 'Fin du jour'} · ${peageTexte(j)}` })
  }
  return lignes.sort((a, b) => Date.parse(a.instant) - Date.parse(b.instant) || (a.genre === 'depart' ? -1 : b.genre === 'depart' ? 1 : 0))
}

export function feuilleDeRoute(v: Voyage | VoyagePartage): Feuille {
  const c = v.calcul
  const jours = c?.jours ?? []
  const veh = c?.vehicule ?? v.vehicule
  const hotels = jours.reduce((s, j) => s + (j.hotel?.montant_cents ?? 0), 0)
  const aSaisir = jours.some((j) => j.nuit && j.hotel?.prix_nuit_cents == null)
  const complet = jours.every(avecCarburant)
  return {
    titre: v.titre,
    periode: periode(jours[0]?.depart.heure ?? null, jours.at(-1)?.arrivee.heure ?? null),
    vehicule: veh ? `${veh.nom} · ${CARBURANTS[veh.carburant].toLowerCase()} · ${String(veh.conso_l_100).replace('.', ',')} L/100` : '',
    jours: jours.map((j, i) => ({
      index: j.index,
      titre: `${dateLongue(j.depart.heure)} · ${km(j.distance_m)} · ${duree(j.duree_conduite_s)}`,
      resume: `${km(j.distance_m)} · ${duree(j.duree_conduite_s)} de route`,
      lignes: lignesDuJour(v, j, i === jours.length - 1),
      total: total(j.total_cents, false, avecCarburant(j)),
      hotelASaisir: !!j.nuit && j.hotel?.prix_nuit_cents == null,
    })),
    couts: c ? [
      { label: veh ? CARBURANTS[veh.carburant] : 'Carburant', valeur: complet ? euros(c.totaux.carburant_cents) : 'prix inconnu' },
      { label: 'Péage', valeur: euros(c.totaux.peage_cents) },
      { label: 'Hôtel', valeur: aSaisir && !hotels ? 'à saisir' : euros(c.totaux.hotel_cents) },
      { label: 'Total', valeur: total(c.totaux.total_cents, false, complet) },
    ] : [],
    credits: CREDITS,
  }
}

export function feuilleTexte(f: Feuille): string {
  const blocs = [`${f.titre}${f.periode ? ` · ${f.periode}` : ''}`, f.vehicule].filter(Boolean)
  for (const j of f.jours) blocs.push('', j.titre, ...j.lignes.map((l) => `${l.heure}  ${l.titre} — ${l.detail}`), `Coût du jour : ${j.total}${j.hotelASaisir ? ' + hôtel' : ''}`)
  if (f.couts.length) blocs.push('', f.couts.map((c) => `${c.label} ${c.valeur}`).join(' · '))
  return `${blocs.join('\n')}\n`
}

export type PointApercu = { lat: number; lon: number; genre: 'depart' | 'nuit' | 'arrivee' | 'arret' }

export function pointsApercu(v: Pick<Voyage, 'calcul'>): PointApercu[] {
  const jours = v.calcul?.jours ?? []
  if (!jours.length) return []
  const points: PointApercu[] = [{ lat: jours[0].depart.lat, lon: jours[0].depart.lon, genre: 'depart' }]
  for (const j of jours) {
    for (const p of j.passages) if (p.type === 'arret') points.push({ lat: p.lat, lon: p.lon, genre: 'arret' })
    points.push(j.nuit ? { lat: j.nuit.lat, lon: j.nuit.lon, genre: 'nuit' } : { lat: j.arrivee.lat, lon: j.arrivee.lon, genre: 'arrivee' })
  }
  return points
}

export interface ResumeCarte { titre: string; periode: string; distance: string; route: string; cout: string; lignes: { quand: string; texte: string }[]; couts: string }

export function resumeCarte(v: Voyage | VoyagePartage): ResumeCarte | null {
  const c = v.calcul
  if (!c?.jours.length) return null
  const premier = c.jours[0].depart.heure
  const lignes: { quand: string; texte: string }[] = []
  for (const j of c.jours) {
    const quand = (iso: string) => (j.index ? jourCourt(iso) : heure(iso))
    if (!j.index) lignes.push({ quand: heure(j.depart.heure), texte: j.depart.nom })
    for (const p of j.passages) if (p.type === 'arret') lignes.push({ quand: quand(p.arrivee), texte: p.nom })
    if (j.nuit) lignes.push({ quand: quand(j.nuit.heure), texte: ['Nuit', [...new Set([j.nuit.hebergement?.nom, j.arrivee.nom].filter(Boolean))].join(', ')].filter(Boolean).join(' · ') })
    else lignes.push({ quand: quand(j.arrivee.heure), texte: `${j.arrivee.nom}${j.index ? ` · arrivée ${heure(j.arrivee.heure)}` : ''}` })
  }
  const carburant = c.vehicule ? CARBURANTS[c.vehicule.carburant] : 'Carburant'
  const hotels = c.jours.some((j) => j.nuit && j.hotel?.prix_nuit_cents == null) && !c.totaux.hotel_cents ? 'à saisir' : euros(c.totaux.hotel_cents)
  const complet = c.jours.every(avecCarburant)
  return {
    titre: v.titre,
    periode: periode(premier, c.jours.at(-1)?.arrivee.heure ?? null),
    distance: km(c.totaux.distance_m),
    route: duree(c.totaux.duree_conduite_s),
    cout: total(c.totaux.total_cents, false, complet),
    lignes,
    couts: `${carburant} ${complet ? euros(c.totaux.carburant_cents) : 'prix inconnu'} · Péage ${euros(c.totaux.peage_cents)} · Hôtel ${hotels}`,
  }
}

export interface SegmentFrise { genre: 'route' | 'arret' | 'pause' | 'nuit'; poids: number }

export function frise(j: Jour): { segments: SegmentFrise[]; reperes: string[] } {
  const arrets = [
    ...j.passages.filter((p) => p.type === 'arret').map((p) => ({ genre: 'arret' as const, debut: Date.parse(p.arrivee), fin: Date.parse(p.depart), texte: `Arrêt ${p.nom} ${heure(p.arrivee)}` })),
    ...j.pauses.map((p) => ({ genre: 'pause' as const, debut: Date.parse(p.debut), fin: Date.parse(p.fin), texte: `Pause ${heure(p.debut)}` })),
  ].sort((a, b) => a.debut - b.debut)
  const segments: SegmentFrise[] = []
  let t = Date.parse(j.depart.heure)
  const fin = Date.parse(j.arrivee.heure)
  const total = Math.max(1, fin - t)
  const poids = (d: number) => Math.max(1, Math.round((d / total) * 100))
  for (const a of arrets) {
    if (a.debut > t) segments.push({ genre: 'route', poids: poids(a.debut - t) })
    segments.push({ genre: a.genre, poids: poids(a.fin - a.debut) })
    t = Math.max(t, a.fin)
  }
  if (fin > t) segments.push({ genre: 'route', poids: poids(fin - t) })
  if (j.nuit) segments.push({ genre: 'nuit', poids: 5 })
  const reperes = [...arrets.map((a) => a.texte), ...j.pleins.map((p) => `Plein conseillé km ${Math.round(p.km)}${p.prix_litre_mil ? ` · ${prixLitre(p.prix_litre_mil)}` : ''}`)]
  return { segments, reperes }
}
