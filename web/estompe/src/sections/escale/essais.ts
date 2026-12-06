import type { Calcul, Etape, Hebergements, Jour, Position, Vehicule, Voyage, VoyagePartage, VoyageResume } from './api'
import { encoderPolyline6 } from './polyline'

export const ID_VOYAGE = '0b6c1f4e-8f1a-4d2e-9a77-3c2f5e1d9a10'
export const ID_MESSAGE = '81273645'

const LYON: Position = { lat: 45.764, lon: 4.8357 }
const CLERMONT: Position = { lat: 45.7772, lon: 3.087 }
const BRIVE: Position = { lat: 45.1588, lon: 1.5321 }
const BIARRITZ: Position = { lat: 43.4832, lon: -1.5586 }

const trace1 = encoderPolyline6([LYON, { lat: 45.62, lon: 4.39 }, { lat: 45.73, lon: 3.79 }, CLERMONT, { lat: 45.61, lon: 2.6 }, { lat: 45.45, lon: 2.1 }, BRIVE])
const trace2 = encoderPolyline6([BRIVE, { lat: 44.85, lon: 0.8 }, { lat: 44.2, lon: -0.2 }, { lat: 43.7, lon: -1.05 }, BIARRITZ])

export const vehiculeEssai: Vehicule = { id: '5d2b8c1e-0c6e-4c47-8a1f-7e9b3f2a6c01', nom: 'Clio', carburant: 'gazole', conso_l_100: 5.4, autonomie_km: 750, classe_peage: 1 }

const options = { eviter_peages: false, eviter_autoroutes: false, eviter_ferries: false }
const hotel = { prix_nuit_cents: null, nuits: 1, lien: '' }
const nuit = { heure_limite: null, conduite_max_min: null, distance_max_km: null, point: null, rayon_km: 15, reprise: '08:00' }

export const etapesEssai: Etape[] = [
  { id: 'e1000000-0000-4000-8000-000000000001', position: 0, type: 'depart', nom: 'Lyon', lat: LYON.lat, lon: LYON.lon, depart_at: '2026-06-13T06:00:00Z', duree_min: null, nuit, hotel, options, peage_manuel_cents: null, hebergement: null, fixee: true },
  { id: 'e1000000-0000-4000-8000-000000000002', position: 1, type: 'arret', nom: 'Clermont-Ferrand', lat: CLERMONT.lat, lon: CLERMONT.lon, depart_at: null, duree_min: 20, nuit, hotel, options, peage_manuel_cents: null, hebergement: null, fixee: true },
  { id: 'e1000000-0000-4000-8000-000000000003', position: 2, type: 'nuit', nom: '', lat: null, lon: null, depart_at: null, duree_min: null, nuit: { heure_limite: '19:00', conduite_max_min: 420, distance_max_km: 600, point: null, rayon_km: 15, reprise: '09:00' }, hotel, options, peage_manuel_cents: null, hebergement: null, fixee: false },
  { id: 'e1000000-0000-4000-8000-000000000004', position: 3, type: 'destination', nom: 'Biarritz', lat: BIARRITZ.lat, lon: BIARRITZ.lon, depart_at: null, duree_min: null, nuit, hotel, options, peage_manuel_cents: null, hebergement: null, fixee: true },
]

const jour1: Jour = {
  index: 0, date: '2026-06-13',
  depart: { etape_id: etapesEssai[0].id, nom: 'Lyon', ...LYON, heure: '2026-06-13T06:00:00Z' },
  arrivee: { etape_id: etapesEssai[2].id, nom: 'Brive-la-Gaillarde', ...BRIVE, heure: '2026-06-13T17:00:00Z' },
  distance_m: 478000, duree_conduite_s: 22800, duree_totale_s: 39600,
  geometrie: trace1,
  grandes_routes: ['A47', 'A72', 'A89'],
  passages: [{ etape_id: etapesEssai[1].id, type: 'arret', nom: 'Clermont-Ferrand', ...CLERMONT, km: 165.2, arrivee: '2026-06-13T08:05:00Z', depart: '2026-06-13T08:25:00Z' }],
  pauses: [
    { lat: 45.6, lon: 2.55, km: 238.4, debut: '2026-06-13T10:25:00Z', fin: '2026-06-13T10:45:00Z' },
    { lat: 45.4, lon: 2.0, km: 381.9, debut: '2026-06-13T13:10:00Z', fin: '2026-06-13T13:30:00Z' },
  ],
  nuit: { etape_id: etapesEssai[2].id, raison: 'heure_limite', ...BRIVE, km: 478, heure: '2026-06-13T17:00:00Z', rayon_km: 15, fixee: false, hebergement: null },
  options,
  peage: { montant_cents: 3140, statut: 'exact', km_peage: 310.5, calcule_cents: 3140, troncons: [
    { entree: 'Lyon Est', sortie: 'Clermont-Ferrand', km: 160.1, montant_cents: 1820, statut: 'exact' },
    { entree: 'Clermont-Ferrand', sortie: 'Ussel', km: 150.4, montant_cents: 1320, statut: 'exact' },
  ] },
  carburant: { litres: 25.81, prix_litre_mil: 1508, source: 'trajet', stations: 12, montant_cents: 3892 },
  pleins: [{ station_id: 63000123, adresse: 'Aire de la Combraille', ville: 'Combronde', lat: 45.43, lon: 2.25, km: 342, prix_litre_mil: 1489 }],
  hotel: { prix_nuit_cents: null, nuits: 1, montant_cents: 0, lien: '' },
  total_cents: 7032,
  sans_peage: { distance_m: 465000, duree_conduite_s: 27000, carburant_cents: 3786, total_cents: 3786, ecart_cents: -3246, ecart_s: 4200 },
}

const jour2: Jour = {
  index: 1, date: '2026-06-14',
  depart: { etape_id: etapesEssai[2].id, nom: 'Brive-la-Gaillarde', ...BRIVE, heure: '2026-06-14T07:00:00Z' },
  arrivee: { etape_id: etapesEssai[3].id, nom: 'Biarritz', ...BIARRITZ, heure: '2026-06-14T11:40:00Z' },
  distance_m: 334000, duree_conduite_s: 15600, duree_totale_s: 16800,
  geometrie: trace2,
  grandes_routes: ['A20', 'A89', 'A63'],
  passages: [],
  pauses: [{ lat: 44.4, lon: 0.1, km: 201.3, debut: '2026-06-14T09:00:00Z', fin: '2026-06-14T09:20:00Z' }],
  nuit: null,
  options,
  peage: { montant_cents: 2670, statut: 'estime', km_peage: 296.7, calcule_cents: 2670, troncons: [{ entree: null, sortie: null, km: 296.7, montant_cents: 2670, statut: 'estime' }] },
  carburant: { litres: 18.04, prix_litre_mil: 1508, source: 'trajet', stations: 9, montant_cents: 2720 },
  pleins: [],
  hotel: null,
  total_cents: 5390,
  sans_peage: { distance_m: 341000, duree_conduite_s: 19800, carburant_cents: 2777, total_cents: 2777, ecart_cents: -2613, ecart_s: 4200 },
}

export const calculEssai: Calcul = {
  version: 1, calcule_at: '2026-06-12T16:42:00Z',
  apercu: encoderPolyline6([LYON, { lat: 45.73, lon: 3.79 }, CLERMONT, { lat: 45.45, lon: 2.1 }, BRIVE, { lat: 44.2, lon: -0.2 }, BIARRITZ]),
  vehicule: { nom: 'Clio', carburant: 'gazole', conso_l_100: 5.4, autonomie_km: 750, classe_peage: 1 },
  jours: [jour1, jour2],
  totaux: { distance_m: 812000, duree_conduite_s: 38400, peage_cents: 5810, carburant_cents: 6612, hotel_cents: 0, total_cents: 12422 },
  donnees: { carburants_maj_at: '2026-06-12T15:00:00Z', peages_maj_at: '2026-05-01T00:00:00Z', hebergements_maj_at: '2026-06-08T03:00:00Z' },
}

export const voyageEssai: Voyage = {
  id: ID_VOYAGE, titre: 'Lyon → Biarritz', vehicule_id: vehiculeEssai.id, vehicule: vehiculeEssai,
  pauses: { actives: true, toutes_min: 120, duree_min: 20 }, prix_litre_manuel_mil: null,
  etapes: etapesEssai, calcul: calculEssai, calcul_perime: false,
  created_at: '2026-06-01T10:00:00Z', updated_at: '2026-06-12T16:41:00Z',
}

const { vehicule_id: _, ...sansVehicule } = voyageEssai
export const partageEssai: VoyagePartage = { ...sansVehicule, proprietaire: { id: 'u-lea', pseudo: 'Léa' }, lecture_seule: true }

export const resumesEssai: VoyageResume[] = [
  { id: ID_VOYAGE, titre: 'Lyon → Biarritz', depart_at: '2026-06-13T06:00:00Z', updated_at: '2026-06-12T16:41:00Z', calcule_at: '2026-06-12T16:42:00Z', resume: { jours: 2, distance_m: 812000, duree_conduite_s: 38400, total_cents: 12422 } },
  { id: '7a1e5b0c-2d3f-4e5a-8b6c-9d0e1f2a3b4c', titre: 'Week-end à Annecy', depart_at: '2026-07-04T07:00:00Z', updated_at: '2026-06-10T09:00:00Z', calcule_at: null, resume: null },
  { id: '3c4d5e6f-7a8b-4c9d-8e0f-1a2b3c4d5e6f', titre: 'Tour de Bretagne', depart_at: '2025-08-12T06:00:00Z', updated_at: '2025-08-20T18:00:00Z', calcule_at: '2025-08-11T20:00:00Z', resume: { jours: 6, distance_m: 1430000, duree_conduite_s: 72000, total_cents: 61000 } },
]

export const hebergementsEssai: Hebergements = {
  maj_at: '2026-06-08T03:00:00Z',
  hebergements: [
    { id: 'dt-1', nom: 'Hôtel du Quercy', categorie: 'Hôtel', adresse: '12 avenue de Paris', commune: '19100 Brive-la-Gaillarde', lat: 45.16, lon: 1.53, site_web: 'https://hotel-quercy.example', telephone: '05 55 00 00 01', distance_km: 2.1 },
    { id: 'dt-2', nom: 'Les Volets Bleus', categorie: 'Chambre d’hôtes', adresse: 'Le Bourg', commune: '19600 Larche', lat: 45.12, lon: 1.42, site_web: '', telephone: '05 55 00 00 02', distance_km: 6.8 },
    { id: 'dt-3', nom: 'Hôtel de la Gare', categorie: 'Hôtel', adresse: '3 place de la Gare', commune: '19240 Allassac', lat: 45.26, lon: 1.47, site_web: '', telephone: '', distance_km: 11.4 },
  ],
}

