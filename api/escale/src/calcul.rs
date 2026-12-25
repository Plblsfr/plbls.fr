use std::{collections::HashMap, time::Duration};

use chrono::{DateTime, Days, Utc};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};

use crate::{
    alertes,
    carburant::{self, CARBURANTS, COULOIR_M, FRAICHEUR_JOURS, Station},
    chronologie::{Pauses, chronologie, derouler},
    etat::AppState,
    geo::{Point, Trace, encoder_polyline6, simplifier, simplifier_au_plus},
    heure::{date_locale, instant_local, minutes_locales, rfc3339},
    import::{Source, maj},
    modele::{Etape, TypeEtape, Vehicule, Voyage, valider, vehicule},
    nuit::{Regles, placer},
    peage::{Gare, Peage, peage_du_jour},
    trafic::{Etat, Gene, exclusions},
    valhalla::{
        ErreurRoutage, Itineraire, Lieu, Manoeuvre, Options, SegmentPeage, segments_par_manoeuvres,
    },
};

pub enum ErreurCalcul {
    Incomplet(String),
    Routage(ErreurRoutage),
    Base(sqlx::Error),
}

impl From<sqlx::Error> for ErreurCalcul {
    fn from(e: sqlx::Error) -> Self {
        ErreurCalcul::Base(e)
    }
}

impl From<ErreurRoutage> for ErreurCalcul {
    fn from(e: ErreurRoutage) -> Self {
        ErreurCalcul::Routage(e)
    }
}

const RETOUR_MATIN_MIN: u32 = 240;
const PATIENCE_TRAFIC: Duration = Duration::from_secs(1);
const RETARD_MIN_S: i64 = 180;
const GAIN_MIN_S: f64 = 120.0;
const STATIONS_ESSAYEES: usize = 20;
const STATIONS_PROPOSEES: usize = 6;
const TRANCHE_MIN_M: f64 = 50_000.0;
const ABORDS_STATION_M: f64 = 10_000.0;
const DETOUR_MAX_S: f64 = 480.0;

fn arrondi1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

fn frais(colonne: &str) -> String {
    format!(
        "{colonne} IS NOT NULL AND (prix_maj_at IS NULL OR prix_maj_at > now() - interval '{FRAICHEUR_JOURS} days')"
    )
}

pub async fn stations(
    pool: &PgPool,
    carburant: &str,
    (so, ne): (Point, Point),
) -> Result<Vec<Station>, sqlx::Error> {
    if !CARBURANTS.contains(&carburant) {
        return Ok(Vec::new());
    }
    let lignes = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT id, adresse, ville, lat, lon, {carburant}, coalesce(e.nom, ''), majs ->> '{carburant}'
         FROM voyage_stations LEFT JOIN station_enseignes e USING (id)
         WHERE lat BETWEEN $1 AND $2 AND lon BETWEEN $3 AND $4 AND {}",
        frais(carburant)
    )))
    .bind(so.lat)
    .bind(ne.lat)
    .bind(so.lon)
    .bind(ne.lon)
    .fetch_all(pool)
    .await?;
    lignes
        .iter()
        .map(|r| {
            Ok(Station {
                id: r.try_get(0)?,
                adresse: r.try_get(1)?,
                ville: r.try_get(2)?,
                point: Point::new(r.try_get(3)?, r.try_get(4)?),
                prix_mil: r.try_get::<i32, _>(5)?.max(0) as u32,
                nom: r.try_get(6)?,
                maj: r.try_get(7)?,
            })
        })
        .collect()
}

async fn prix_national(
    pool: &PgPool,
    carburant: &str,
) -> Result<Option<(u32, usize)>, sqlx::Error> {
    if !CARBURANTS.contains(&carburant) {
        return Ok(None);
    }
    let (moyenne, n): (Option<f64>, i64) = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT avg({carburant})::float8, count(*) FROM voyage_stations WHERE {}",
        frais(carburant)
    )))
    .fetch_one(pool)
    .await?;
    Ok(moyenne
        .filter(|_| n > 0)
        .map(|m| (m.round() as u32, n as usize)))
}

async fn gares(pool: &PgPool, (so, ne): (Point, Point)) -> Result<Vec<Gare>, sqlx::Error> {
    let lignes: Vec<(String, String, f64, f64)> = sqlx::query_as(
        "SELECT nom, nom_cle, lat, lon FROM voyage_peage_gares WHERE lat BETWEEN $1 AND $2 AND lon BETWEEN $3 AND $4",
    )
    .bind(so.lat)
    .bind(ne.lat)
    .bind(so.lon)
    .bind(ne.lon)
    .fetch_all(pool)
    .await?;
    Ok(lignes
        .into_iter()
        .map(|(nom, cle, lat, lon)| Gare {
            nom,
            cle,
            point: Point::new(lat, lon),
        })
        .collect())
}

async fn tarifs(
    pool: &PgPool,
    cles: &[String],
    classe: i16,
) -> Result<HashMap<(String, String), u32>, sqlx::Error> {
    if cles.is_empty() {
        return Ok(HashMap::new());
    }
    let lignes: Vec<(String, String, i32)> = sqlx::query_as(
        "SELECT entree_cle, sortie_cle, min(prix_cents) FROM voyage_peage_tarifs
         WHERE classe=$1 AND entree_cle = ANY($2) AND sortie_cle = ANY($2) GROUP BY entree_cle, sortie_cle",
    )
    .bind(classe)
    .bind(cles)
    .fetch_all(pool)
    .await?;
    Ok(lignes
        .into_iter()
        .map(|(e, s, p)| ((e, s), p.max(0) as u32))
        .collect())
}

fn grande_route(nom: &str) -> Option<String> {
    let n: String = nom.chars().filter(|c| !c.is_whitespace()).collect();
    let mut cs = n.chars();
    let premiere = cs.next()?;
    let reste: String = cs.collect();
    (matches!(premiere, 'A' | 'N')
        && !reste.is_empty()
        && reste.len() <= 4
        && reste.chars().all(|c| c.is_ascii_digit()))
    .then_some(n)
}

struct Prix {
    mil: u32,
    source: &'static str,
    stations: usize,
}

async fn prix_du_trajet(
    pool: &PgPool,
    carburant: &str,
    trace: &Trace,
    national: Option<(u32, usize)>,
) -> Result<Prix, sqlx::Error> {
    let candidates = stations(pool, carburant, trace.bbox(COULOIR_M)).await?;
    let (mil, source, stations) = match (carburant::prix_moyen(&candidates, trace), national) {
        (Some((mil, n)), _) => (mil, "trajet", n),
        (None, Some((mil, n))) => (mil, "national", n),
        (None, None) => (0, "aucune", 0),
    };
    Ok(Prix {
        mil,
        source,
        stations,
    })
}

async fn tarifer(
    v: &AppState,
    pool: &PgPool,
    points: &[Point],
    segments: &[SegmentPeage],
    classe: i16,
) -> Result<Peage, sqlx::Error> {
    let proches = gares(pool, Trace::new(points.to_vec()).bbox(3000.0)).await?;
    let mut cles: Vec<String> = proches.iter().map(|g| g.cle.clone()).collect();
    cles.sort();
    cles.dedup();
    let grille = tarifs(pool, &cles, classe).await?;
    let lire = |e: &str, s: &str, _: u8| grille.get(&(e.to_string(), s.to_string())).copied();
    Ok(peage_du_jour(
        segments,
        &proches,
        &lire,
        classe.clamp(1, 5) as u8,
        v.config().reglages.peage_cents_km,
    ))
}

fn manoeuvre_json(m: &Manoeuvre) -> Value {
    let c = &m.consigne;
    json!({
        "type": c.genre, "debut": m.debut, "duree_s": arrondi1(m.temps_s), "sortie": c.sortie,
        "rue": m.rues.first(), "numero": c.numero, "panneau": c.panneau, "voies": c.voies, "texte": c.texte,
        "alerte": c.alerte, "avant": c.avant, "apres": c.apres,
    })
}

fn retard_s(genes: &[Gene]) -> i64 {
    genes.iter().map(|g| g.retard_s).sum()
}

async fn contourner(
    v: &AppState,
    lieux: &[Lieu],
    options: &Options,
    rapide: &Itineraire,
    fermetures: &[Value],
    patience: &mut Duration,
) -> Option<Itineraire> {
    let trace = Trace::new(rapide.points.clone());
    let (etat, genes) = v.trafic.genes(&trace, fermetures, patience).await;
    if retard_s(&genes) < RETARD_MIN_S {
        return None;
    }
    let options = Options {
        exclusions: exclusions(&genes, &trace),
        ..options.clone()
    };
    if options.exclusions.is_empty() {
        return None;
    }
    let autre = v.valhalla.itineraire(lieux, &options).await.ok()?;
    let (etat_autre, restant) = v
        .trafic
        .genes(&Trace::new(autre.points.clone()), fermetures, patience)
        .await;
    if etat_autre == Etat::Absent && etat != Etat::Absent && !genes.iter().any(|g| g.fermee) {
        return None;
    }
    let duree = |it: &Itineraire, g: &[Gene]| chronologie(it).total_s() + retard_s(g) as f64;
    (duree(&autre, &restant) + GAIN_MIN_S <= duree(rapide, &genes)).then_some(autre)
}

pub struct Demande<'a> {
    pub points: &'a [Point],
    pub options: Options,
    pub recalcul: bool,
    pub carburant: Option<&'a str>,
    pub conso_l_100: Option<f64>,
}

pub async fn trajets(
    v: &AppState,
    pool: &PgPool,
    demande: Demande<'_>,
    vehicule: Option<&Vehicule>,
) -> Result<Value, ErreurCalcul> {
    let Demande {
        points,
        options,
        recalcul,
        carburant,
        conso_l_100,
    } = demande;
    let lieux: Vec<Lieu> = points
        .iter()
        .map(|point| Lieu {
            point: *point,
            arret: true,
        })
        .collect();
    let eviter_peages = options.exclure_peages;
    let rapide = v.valhalla.itineraire(&lieux, &options).await?;
    let fermetures = alertes::fermetures(pool).await?;
    let mut patience = PATIENCE_TRAFIC;
    let sans_bouchon = contourner(v, &lieux, &options, &rapide, &fermetures, &mut patience).await;
    let sans_peage = if rapide.a_peage && !eviter_peages && !recalcul {
        let options = Options {
            exclure_peages: true,
            ..options
        };
        v.valhalla.itineraire(&lieux, &options).await.ok()
    } else {
        None
    };
    let classe = vehicule.map_or(1, |x| x.classe_peage);
    let carburant = carburant
        .or(vehicule.map(|x| x.carburant.as_str()))
        .unwrap_or(carburant::CARBURANT_DEFAUT);
    let conso_connue = conso_l_100.or(vehicule.map(|x| x.conso_l_100));
    let conso = conso_connue.unwrap_or(carburant::CONSO_DEFAUT_L_100);
    let national = prix_national(pool, carburant).await?;
    let radars_connus = !recalcul && maj(pool, &[Source::Radars]).await?.is_some();
    let detour = sans_bouchon.is_some();
    let mut sortie = Vec::new();
    let premier = if eviter_peages {
        "sans_peage"
    } else {
        "rapide"
    };
    for (genre, it) in [
        (premier, Some(rapide)),
        ("sans_bouchon", sans_bouchon),
        ("sans_peage", sans_peage),
    ] {
        let Some(it) = it else { continue };
        if recalcul && genre == premier && detour {
            continue;
        }
        let chrono = chronologie(&it);
        let simple = simplifier(&it.points, 5.0);
        let peage = if it.a_peage && genre != "sans_peage" && !recalcul {
            let segments = match v.valhalla.peages(&simple).await {
                Ok(s) => s,
                Err(_) => segments_par_manoeuvres(&it, &chrono.trace),
            };
            tarifer(v, pool, &simple, &segments, classe).await?
        } else {
            Peage::aucun()
        };
        let prix = prix_du_trajet(pool, carburant, &Trace::new(simple.clone()), national).await?;
        let distance_m = it.distance_m();
        let litres = carburant::litres(distance_m, conso);
        let montant = carburant::montant_cents(litres, prix.mil);
        let mut routes: Vec<String> = Vec::new();
        for r in it.manoeuvres.iter().flat_map(|m| &m.rues) {
            if let Some(r) = grande_route(r)
                && !routes.contains(&r)
                && routes.len() < 8
            {
                routes.push(r);
            }
        }
        let (etat, genes) = v
            .trafic
            .genes(&chrono.trace, &fermetures, &mut patience)
            .await;
        let radars = if radars_connus {
            Some(alertes::compter_zones(pool, &Trace::new(simple)).await?)
        } else {
            None
        };
        let limites = v.valhalla.limites(&it).await;
        sortie.push(json!({
            "type": genre,
            "retard_s": genes.iter().filter(|g| !g.fermee).map(|g| g.retard_s).sum::<i64>(),
            "fermeture": genes.iter().any(|g| g.fermee),
            "trafic": v.trafic.json(etat, chrono.trace.longueur_m()),
            "limites": limites.iter().map(|l| json!([l.debut, l.kmh, l.double_sens])).collect::<Vec<_>>(),
            "geometrie": encoder_polyline6(&it.points),
            "distance_m": distance_m.round() as i64,
            "duree_s": chrono.total_s().round() as i64,
            "radars": radars,
            "routes": routes,
            "manoeuvres": it.manoeuvres.iter().map(manoeuvre_json).collect::<Vec<_>>(),
            "peage": peage.json(),
            "carburant": {
                "litres": arrondi1(litres), "prix_litre_mil": prix.mil, "source": prix.source,
                "montant_cents": montant, "carburant": carburant, "conso_l_100": conso, "par_defaut": conso_connue.is_none(),
            },
            "total_cents": peage.montant_cents + montant,
        }));
    }
    Ok(json!({"trajets": sortie}))
}

pub async fn stations_du_trajet(
    v: &AppState,
    carburant: &str,
    points: Vec<Point>,
    options: &Options,
) -> Result<Vec<Value>, ErreurCalcul> {
    let trace = Trace::new(simplifier(&points, 5.0));
    let mut proches: Vec<(f64, Station)> = stations(v.pool(), carburant, trace.bbox(COULOIR_M))
        .await?
        .into_iter()
        .filter_map(|s| {
            let (m, ecart) = trace.projeter(s.point);
            (ecart <= COULOIR_M && m > 0.0 && m < trace.longueur_m()).then_some((m, s))
        })
        .collect();
    proches.sort_by_key(|(_, s)| s.prix_mil);
    let tranche_m = (trace.longueur_m() / STATIONS_PROPOSEES as f64).max(TRANCHE_MIN_M);
    let mut vues: HashMap<usize, usize> = HashMap::new();
    let mut essais: Vec<(usize, f64, Station)> = proches
        .into_iter()
        .map(|(m, s)| {
            let rang = vues.entry((m / tranche_m) as usize).or_default();
            *rang += 1;
            (*rang, m, s)
        })
        .collect();
    essais.sort_by_key(|(rang, _, _)| *rang);
    let mut sortie = Vec::new();
    for (_, m, s) in essais.into_iter().take(STATIONS_ESSAYEES) {
        let duree = async |points: &[Point]| {
            let lieux: Vec<Lieu> = points
                .iter()
                .map(|point| Lieu {
                    point: *point,
                    arret: true,
                })
                .collect();
            let it = v.valhalla.itineraire(&lieux, options).await?;
            Ok::<f64, ErreurRoutage>(it.legs.iter().map(|l| l.temps_s).sum())
        };
        let (avant, apres) = (
            trace.point_a(m - ABORDS_STATION_M),
            trace.point_a(m + ABORDS_STATION_M),
        );
        let detour = match (
            duree(&[avant, s.point, apres]).await,
            duree(&[avant, apres]).await,
        ) {
            (Ok(avec), Ok(sans)) => (avec - sans).max(0.0),
            (Err(ErreurRoutage::SansItineraire), _) | (_, Err(ErreurRoutage::SansItineraire)) => {
                continue;
            }
            (Err(e), _) | (_, Err(e)) => return Err(e.into()),
        };
        if detour > DETOUR_MAX_S {
            continue;
        }
        let station = json!({
            "id": s.id.to_string(), "nom": s.nom, "adresse": s.adresse, "ville": s.ville,
            "lat": s.point.lat, "lon": s.point.lon, "prix_mil": s.prix_mil, "prix_maj_at": s.maj,
            "distance_m": m.round() as i64, "detour_s": detour.round() as i64,
        });
        sortie.push((s.prix_mil, station));
        if sortie.len() == STATIONS_PROPOSEES {
            break;
        }
    }
    sortie.sort_by_key(|(prix, _)| *prix);
    Ok(sortie.into_iter().map(|(_, station)| station).collect())
}

fn lieu_json(e: &Etape, p: Point, heure: DateTime<Utc>) -> Value {
    json!({"etape_id": e.id, "nom": e.nom, "lat": p.lat, "lon": p.lon, "heure": rfc3339(heure)})
}

pub async fn calculer(
    v: &AppState,
    pool: &PgPool,
    voyage: &Voyage,
    etapes: &[Etape],
) -> Result<Value, ErreurCalcul> {
    if etapes.len() < 2 {
        return Err(ErreurCalcul::Incomplet(
            "voyage incomplet : un départ et une destination au moins".into(),
        ));
    }
    valider(etapes).map_err(ErreurCalcul::Incomplet)?;
    if !v.valhalla.configure() {
        return Err(ErreurRoutage::NonConfigure.into());
    }
    let vehicule: Option<Vehicule> = match &voyage.vehicule_id {
        Some(id) => vehicule(pool, id, &voyage.user_sub).await?,
        None => None,
    };
    let pauses = Pauses {
        actives: voyage.pauses_actives,
        toutes_s: f64::from(voyage.pause_toutes_min) * 60.0,
        duree_s: f64::from(voyage.pause_duree_min) * 60.0,
    };
    let classe = vehicule.as_ref().map_or(1, |x| x.classe_peage);
    let (carburant_profil, conso) = vehicule.as_ref().map_or(
        (carburant::CARBURANT_DEFAUT, carburant::CONSO_DEFAUT_L_100),
        |x| (x.carburant.as_str(), x.conso_l_100),
    );
    let national = prix_national(pool, carburant_profil).await?;
    let bornes: Vec<usize> = (0..etapes.len())
        .filter(|&i| i == 0 || i == etapes.len() - 1 || etapes[i].type_ == TypeEtape::Nuit)
        .collect();
    let mut point_depart = etapes[0]
        .point
        .ok_or_else(|| ErreurCalcul::Incomplet("départ sans lieu".into()))?;
    let mut heure_depart = etapes[0]
        .depart_at
        .ok_or_else(|| ErreurCalcul::Incomplet("départ sans date".into()))?;
    let mut jours: Vec<serde_json::Map<String, Value>> = Vec::new();
    let mut traces: Vec<Vec<Point>> = Vec::new();
    for (k, w) in bornes.windows(2).enumerate() {
        let (s, f) = (w[0], w[1]);
        let (debut, fin) = (&etapes[s], &etapes[f]);
        let intermediaires = &etapes[s + 1..f];
        let opts = Options {
            eviter_peages: debut.options.eviter_peages,
            eviter_autoroutes: debut.options.eviter_autoroutes,
            eviter_ferries: debut.options.eviter_ferries,
            exclure_peages: false,
            ..Options::default()
        };
        let a_regles = fin.type_ == TypeEtape::Nuit && !fin.fixee();
        let point_fin = if a_regles {
            etapes.get(f + 1).and_then(|e| e.point)
        } else {
            fin.point
        }
        .ok_or_else(|| ErreurCalcul::Incomplet("étape sans lieu".into()))?;
        let mut lieux = vec![Lieu {
            point: point_depart,
            arret: true,
        }];
        for e in intermediaires {
            lieux.push(Lieu {
                point: e
                    .point
                    .ok_or_else(|| ErreurCalcul::Incomplet("étape sans lieu".into()))?,
                arret: e.type_ == TypeEtape::Arret,
            });
        }
        lieux.push(Lieu {
            point: point_fin,
            arret: true,
        });
        let it = v.valhalla.itineraire(&lieux, &opts).await?;
        let chrono = chronologie(&it);
        let longueur = chrono.trace.longueur_m();
        let mut legs = it.legs.iter();
        let mut positions: Vec<(f64, &Etape)> = Vec::new();
        for e in intermediaires {
            let m = if e.type_ == TypeEtape::Arret {
                legs.next()
                    .and_then(|l| chrono.trace.cumul_m.get(l.fin).copied())
                    .unwrap_or(0.0)
            } else {
                chrono.trace.projeter(e.point.unwrap_or(point_fin)).0
            };
            positions.push((m, e));
        }
        let arrets: Vec<(f64, u32)> = positions
            .iter()
            .filter(|(_, e)| e.type_ == TypeEtape::Arret)
            .map(|(m, e)| (*m, e.duree_min.unwrap_or(0).max(0) as u32 * 60))
            .collect();
        let mut fin_m = longueur;
        let mut raison = "fixee";
        if a_regles {
            let n = &fin.nuit;
            let d0 = derouler(&chrono, heure_depart, &arrets, &pauses, longueur);
            let regles = Regles {
                heure_limite_min: n.heure_limite_min.map(|x| x.max(0) as u32),
                conduite_max_s: n.conduite_max_min.map(|x| x.max(0) as u32 * 60),
                distance_max_m: n.distance_max_km.map(|x| f64::from(x) * 1000.0),
                point: n.point,
            };
            let p = placer(&d0, &chrono, &regles);
            let plancher = positions.iter().map(|(m, _)| *m).fold(0.0, f64::max);
            fin_m = p.m.max(plancher).min(longueur);
            raison = p.raison.code();
        }
        let d = derouler(&chrono, heure_depart, &arrets, &pauses, fin_m);
        let geometrie = chrono.trace.couper(0.0, fin_m);
        let point_arrivee = if a_regles {
            chrono.trace.point_a(fin_m)
        } else {
            point_fin
        };
        let fraction = if longueur > 0.0 {
            fin_m / longueur
        } else {
            1.0
        };
        let distance_m = it.distance_m() * fraction;
        let conduite_s = d.conduite_a(fin_m);
        let heure_arrivee = d.heure_a(fin_m);
        let simple = simplifier(&geometrie, 5.0);
        let peage = if opts.eviter_peages || !it.a_peage {
            Peage::aucun()
        } else {
            let segments = match v.valhalla.peages(&simple).await {
                Ok(s) => s,
                Err(_) => segments_par_manoeuvres(&it, &chrono.trace)
                    .into_iter()
                    .filter(|s| s.debut_m < fin_m)
                    .map(|mut s| {
                        s.fin_m = s.fin_m.min(fin_m);
                        s.noeuds.clear();
                        s
                    })
                    .collect(),
            };
            tarifer(v, pool, &simple, &segments, classe).await?
        }
        .avec_manuel(debut.peage_manuel_cents.map(|x| x.max(0) as u32));
        let trace_jour = Trace::new(simple.clone());
        let prix = match voyage.prix_litre_manuel_mil {
            Some(m) => Prix {
                mil: m.max(0) as u32,
                source: "manuel",
                stations: 0,
            },
            None => prix_du_trajet(pool, carburant_profil, &trace_jour, national).await?,
        };
        let cout_carburant = |dist: f64| -> u32 {
            carburant::montant_cents(carburant::litres(dist, conso), prix.mil)
        };
        let carburant_json = json!({
            "litres": arrondi1(carburant::litres(distance_m, conso)),
            "prix_litre_mil": prix.mil, "source": prix.source, "stations": prix.stations,
            "montant_cents": cout_carburant(distance_m),
            "conso_l_100": conso, "par_defaut": vehicule.is_none(),
        });
        let hotel_cents = if fin.type_ == TypeEtape::Nuit {
            fin.hotel.prix_nuit_cents.unwrap_or(0).max(0) as u32 * fin.hotel.nuits.max(1) as u32
        } else {
            0
        };
        let hotel_json = (fin.type_ == TypeEtape::Nuit).then(|| {
            json!({"prix_nuit_cents": fin.hotel.prix_nuit_cents, "nuits": fin.hotel.nuits,
                   "montant_cents": hotel_cents, "lien": fin.hotel.lien})
        });
        let total = peage.montant_cents + cout_carburant(distance_m) + hotel_cents;
        let sans_peage = if !opts.eviter_peages && (it.a_peage || peage.km_peage > 0.0) {
            let mut sans = lieux.clone();
            if let Some(l) = sans.last_mut() {
                l.point = point_arrivee;
            }
            match v
                .valhalla
                .itineraire(
                    &sans,
                    &Options {
                        exclure_peages: true,
                        ..opts
                    },
                )
                .await
            {
                Ok(it2) => {
                    let dist2 = it2.distance_m();
                    let duree2 = chronologie(&it2).total_s();
                    let carb2 = cout_carburant(dist2);
                    let total2 = carb2 + hotel_cents;
                    Some(json!({
                        "distance_m": dist2.round() as i64, "duree_conduite_s": duree2.round() as i64,
                        "carburant_cents": carb2, "total_cents": total2,
                        "ecart_cents": i64::from(total2) - i64::from(total),
                        "ecart_s": (duree2 - conduite_s).round() as i64,
                    }))
                }
                Err(_) => None,
            }
        } else {
            None
        };
        let mut routes: Vec<String> = Vec::new();
        for m in &it.manoeuvres {
            if chrono
                .trace
                .cumul_m
                .get(m.debut)
                .is_some_and(|c| *c < fin_m)
            {
                for r in m.rues.iter().filter_map(|r| grande_route(r)) {
                    if !routes.contains(&r) && routes.len() < 8 {
                        routes.push(r);
                    }
                }
            }
        }
        let passages: Vec<Value> = positions
            .iter()
            .filter(|(m, _)| *m <= fin_m + 1e-6)
            .map(|(m, e)| {
                let arrivee = d.heure_a(*m);
                let depart = arrivee + chrono::Duration::minutes(i64::from(e.duree_min.unwrap_or(0)));
                let p = e.point.unwrap_or(point_fin);
                json!({"etape_id": e.id, "type": e.type_.code(), "nom": e.nom, "lat": p.lat, "lon": p.lon,
                       "km": arrondi1(m / 1000.0), "arrivee": rfc3339(arrivee), "depart": rfc3339(depart)})
            })
            .collect();
        let pauses_json: Vec<Value> = d
            .pauses()
            .map(|h| {
                let p = chrono.trace.point_a(h.m);
                json!({"lat": p.lat, "lon": p.lon, "km": arrondi1(h.m / 1000.0),
                       "debut": rfc3339(crate::chronologie::instant(heure_depart, h.debut_s)),
                       "fin": rfc3339(crate::chronologie::instant(heure_depart, h.fin_s))})
            })
            .collect();
        let nuit_json = (fin.type_ == TypeEtape::Nuit).then(|| {
            json!({"etape_id": fin.id, "raison": raison, "lat": point_arrivee.lat, "lon": point_arrivee.lon,
                   "km": arrondi1(fin_m / 1000.0), "heure": rfc3339(heure_arrivee), "rayon_km": fin.nuit.rayon_km,
                   "fixee": fin.fixee(), "hebergement": fin.hebergement.as_ref().map(|h| h.json())})
        });
        let mut jour = serde_json::Map::new();
        jour.insert("index".into(), json!(k));
        jour.insert(
            "date".into(),
            json!(date_locale(heure_depart).format("%Y-%m-%d").to_string()),
        );
        jour.insert(
            "depart".into(),
            lieu_json(debut, point_depart, heure_depart),
        );
        jour.insert(
            "arrivee".into(),
            lieu_json(fin, point_arrivee, heure_arrivee),
        );
        jour.insert("distance_m".into(), json!(distance_m.round() as i64));
        jour.insert("duree_conduite_s".into(), json!(conduite_s.round() as i64));
        jour.insert(
            "duree_totale_s".into(),
            json!(d.duree_totale_s().round() as i64),
        );
        jour.insert("geometrie".into(), json!(encoder_polyline6(&simple)));
        jour.insert("grandes_routes".into(), json!(routes));
        jour.insert("passages".into(), json!(passages));
        jour.insert("pauses".into(), json!(pauses_json));
        jour.insert("nuit".into(), nuit_json.unwrap_or(Value::Null));
        jour.insert("options".into(), debut.options.json());
        jour.insert("peage".into(), peage.json());
        jour.insert("carburant".into(), carburant_json);
        jour.insert("pleins".into(), json!([]));
        jour.insert("hotel".into(), hotel_json.unwrap_or(Value::Null));
        jour.insert("total_cents".into(), json!(total));
        jour.insert("sans_peage".into(), sans_peage.unwrap_or(Value::Null));
        jours.push(jour);
        traces.push(geometrie);
        if fin.type_ == TypeEtape::Nuit {
            point_depart = point_arrivee;
            let date = date_locale(heure_arrivee);
            let nuits = u64::from(fin.hotel.nuits.max(1) as u16);
            let decalage = if minutes_locales(heure_arrivee) < RETOUR_MATIN_MIN {
                nuits - 1
            } else {
                nuits
            };
            let reprise = instant_local(
                date + Days::new(decalage),
                fin.nuit.reprise_min.max(0) as u32,
            );
            heure_depart = reprise.max(heure_arrivee);
        }
    }
    let mut tout: Vec<Point> = Vec::new();
    let mut debuts = Vec::new();
    for t in &traces {
        debuts.push(Trace::new(tout.clone()).longueur_m());
        if tout.last().is_some() && t.first() == tout.last() {
            tout.extend(&t[1..]);
        } else {
            tout.extend(t);
        }
    }
    if let Some(x) = &vehicule {
        let trace = Trace::new(simplifier(&tout, 50.0));
        let candidates = stations(pool, &x.carburant, trace.bbox(COULOIR_M)).await?;
        for p in carburant::pleins(&candidates, &trace, f64::from(x.autonomie_km) * 1000.0) {
            let k = debuts.iter().rposition(|d| *d <= p.m).unwrap_or(0);
            if let Some(Value::Array(l)) = jours[k].get_mut("pleins") {
                l.push(p.json(debuts[k]));
            }
        }
    }
    let somme = |cle: &str, sous: Option<&str>| -> i64 {
        jours
            .iter()
            .map(|j| match sous {
                Some(s) => j[cle][s].as_i64().unwrap_or(0),
                None => j[cle].as_i64().unwrap_or(0),
            })
            .sum()
    };
    let totaux = json!({
        "distance_m": somme("distance_m", None),
        "duree_conduite_s": somme("duree_conduite_s", None),
        "peage_cents": somme("peage", Some("montant_cents")),
        "carburant_cents": somme("carburant", Some("montant_cents")),
        "hotel_cents": somme("hotel", Some("montant_cents")),
        "total_cents": somme("total_cents", None),
    });
    Ok(json!({
        "version": 1,
        "calcule_at": rfc3339(Utc::now()),
        "apercu": encoder_polyline6(&simplifier_au_plus(&tout, 200)),
        "vehicule": vehicule.as_ref().map(|x| json!({
            "nom": x.nom, "carburant": x.carburant, "conso_l_100": x.conso_l_100,
            "autonomie_km": x.autonomie_km, "classe_peage": x.classe_peage,
        })),
        "jours": jours,
        "totaux": totaux,
        "donnees": {
            "carburants_maj_at": maj(pool, &[Source::Carburants]).await?,
            "peages_maj_at": maj(pool, &[Source::PeagesGares, Source::PeagesTarifs]).await?,
            "hebergements_maj_at": maj(pool, &[Source::Datatourisme]).await?,
        },
    }))
}

#[cfg(test)]
mod tests {
    use super::grande_route;

    #[test]
    fn grandes_routes() {
        assert_eq!(grande_route("A6").as_deref(), Some("A6"));
        assert_eq!(grande_route("N 7").as_deref(), Some("N7"));
        for r in ["Avenue Foch", "A", "D974", "A12345"] {
            assert_eq!(grande_route(r), None, "{r}");
        }
    }
}
