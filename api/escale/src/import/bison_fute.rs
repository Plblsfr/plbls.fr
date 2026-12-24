use chrono::{DateTime, Days, TimeDelta, Utc};
use quick_xml::{Reader, events::Event};
use sqlx::PgPool;

use super::{LOT, carburants::instant};
use crate::{
    geo::{Point, cap, distance_m, en_france, encoder_polyline6, simplifier},
    heure,
    valhalla::{Client, Lieu, Options},
};

const EPHEMERE_H: i64 = 24;
const LIMITES_KMH: std::ops::RangeInclusive<f64> = 10.0..=130.0;
const DETOUR_MAX: f64 = 1.5;
const JOURS_CHERCHES: u64 = 8;

#[derive(Debug, PartialEq)]
pub struct Incident {
    pub id: String,
    pub genre: &'static str,
    pub titre: String,
    pub route: String,
    pub point: Point,
    pub fin_point: Option<Point>,
    pub cap: Option<i16>,
    pub longueur_m: Option<i32>,
    pub kmh: Option<i16>,
    pub geometrie: Option<String>,
    pub debut: DateTime<Utc>,
    pub fin: Option<DateTime<Utc>>,
}

#[derive(Default)]
struct Brut {
    id: String,
    nature: String,
    precision: String,
    statut: String,
    debut: Option<DateTime<Utc>>,
    fin: Option<DateTime<Utc>>,
    version: Option<DateTime<Utc>>,
    lat: Option<f64>,
    de: Option<Point>,
    vers: Option<Point>,
    seul: Option<Point>,
    valeur: String,
    route: String,
    longueur: Option<i32>,
    kmh: Option<i16>,
    deux_sens: bool,
    bretelle: bool,
    periode: Option<Periode>,
    hors_repos: bool,
    incomprise: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Periode {
    Jour,
    Nuit,
}

impl Periode {
    fn heures(self, debut: u32, fin: u32) -> (u32, u32) {
        match self {
            Periode::Jour => (
                if (300..=720).contains(&debut) {
                    debut
                } else {
                    420
                },
                if (721..=1320).contains(&fin) {
                    fin
                } else {
                    1200
                },
            ),
            Periode::Nuit => {
                let fin = if fin <= 600 { fin } else { 360 };
                let tenable = debut >= 1080 || debut < fin;
                (if tenable { debut } else { 1260 }, fin)
            }
        }
    }
}

fn creneau(
    b: &Brut,
    debut: DateTime<Utc>,
    maintenant: DateTime<Utc>,
) -> Option<(DateTime<Utc>, Option<DateTime<Utc>>)> {
    let Some(periode) = b.periode.filter(|_| !b.incomprise) else {
        return Some((debut, b.fin));
    };
    let borne = |t: Option<DateTime<Utc>>| t.map_or(u32::MAX, heure::minutes_locales);
    let (ouvre, ferme) = periode.heures(borne(Some(debut)), borne(b.fin));
    let veille = heure::date_locale(debut.max(maintenant)) - Days::new(1);
    (0..=JOURS_CHERCHES)
        .map(|i| veille + Days::new(i))
        .filter(|jour| !(b.hors_repos && heure::jour_de_repos(*jour)))
        .map(|jour| {
            let lendemain = Days::new(u64::from(ferme <= ouvre));
            let fin = heure::instant_local(jour + lendemain, ferme);
            (
                heure::instant_local(jour, ouvre).max(debut),
                b.fin.map_or(fin, |f| f.min(fin)),
            )
        })
        .find(|(d, f)| d < f && *f > maintenant)
        .map(|(d, f)| (d, Some(f)))
}

fn nature(b: &Brut) -> Option<(&'static str, &'static str)> {
    let lue = nature_ecrite(b)?;
    match lue.0 {
        "fermeture" | "limitation" if b.incomprise => None,
        "fermeture" if b.bretelle => Some(("voie_fermee", "Bretelle fermée")),
        "limitation" if b.bretelle => None,
        _ => Some(lue),
    }
}

fn nature_ecrite(b: &Brut) -> Option<(&'static str, &'static str)> {
    Some(match (b.nature.as_str(), b.precision.as_str()) {
        ("Accident", _) => ("accident", "Accident"),
        ("AbnormalTraffic", "slowTraffic") => ("bouchon", "Ralentissement"),
        ("AbnormalTraffic", _) => ("bouchon", "Bouchon"),
        ("VehicleObstruction", "vehicleOnFire") => ("vehicule", "Véhicule en feu"),
        ("VehicleObstruction", _) => ("vehicule", "Véhicule arrêté"),
        ("GeneralObstruction", "objectOnTheRoad") => ("obstacle", "Objet sur la route"),
        ("GeneralObstruction", "peopleOnRoadway") => ("obstacle", "Piétons sur la route"),
        ("EnvironmentalObstruction", "flooding") => ("obstacle", "Route inondée"),
        ("EnvironmentalObstruction", "rockfalls") => ("obstacle", "Chute de pierres"),
        ("InfrastructureDamageObstruction", _) => ("obstacle", "Chaussée abîmée"),
        ("GeneralObstruction" | "EnvironmentalObstruction" | "AnimalPresenceObstruction", _) => {
            ("obstacle", "Obstacle sur la route")
        }
        ("MaintenanceWorks" | "ConstructionWorks", _) => ("travaux", "Travaux"),
        (
            "RoadOrCarriagewayOrLaneManagement",
            "roadClosed" | "closedPermanentlyForTheWinter" | "carriagewayClosures",
        ) => ("fermeture", "Route fermée"),
        ("RoadOrCarriagewayOrLaneManagement", "laneClosures") => ("voie_fermee", "Voie fermée"),
        ("RoadOrCarriagewayOrLaneManagement", "singleAlternateLineTraffic") => {
            ("voie_fermee", "Circulation alternée")
        }
        ("RoadOrCarriagewayOrLaneManagement", "narrowLanes" | "contraflow") => {
            ("voie_fermee", "Voies modifiées")
        }
        ("WeatherRelatedRoadConditions", "snowOnTheRoad") => ("meteo", "Neige sur la route"),
        ("WeatherRelatedRoadConditions" | "PoorEnvironmentConditions", _) => {
            ("meteo", "Chaussée dangereuse")
        }
        ("SpeedManagement", _) if b.kmh.is_some() => ("limitation", "Limitation temporaire"),
        _ => return None,
    })
}

fn nettoyer(b: Brut, maintenant: DateTime<Utc>) -> Option<Incident> {
    let (genre, titre) = nature(&b)?;
    let debut = b.debut?;
    if b.statut == "suspended" || b.fin.is_some_and(|f| f <= maintenant) {
        return None;
    }
    let ephemere = matches!(genre, "accident" | "bouchon" | "vehicule");
    if ephemere && b.version.unwrap_or(debut) < maintenant - TimeDelta::hours(EPHEMERE_H) {
        return None;
    }
    let (debut, fin) = creneau(&b, debut, maintenant)?;
    let point = b.de.or(b.seul).or(b.vers).filter(|p| en_france(*p))?;
    let suite = b.vers.filter(|v| distance_m(point, *v) > 50.0);
    Some(Incident {
        id: b.id,
        genre,
        titre: b
            .kmh
            .filter(|_| genre == "limitation")
            .map_or_else(|| titre.to_string(), |k| format!("Limitation à {k} km/h")),
        route: b.route.chars().take(40).collect(),
        point,
        fin_point: suite,
        cap: suite
            .filter(|_| !b.deux_sens)
            .map(|v| cap(point, v).round() as i16 % 360),
        longueur_m: b
            .longueur
            .or(suite.map(|v| distance_m(point, v).round() as i32)),
        kmh: b.kmh,
        geometrie: None,
        debut,
        fin,
    })
}

pub fn lire(octets: &[u8], maintenant: DateTime<Utc>) -> Result<Vec<Incident>, String> {
    let illisible = |e: &dyn std::fmt::Display| format!("XML Bison Futé illisible : {e}");
    let mut lecteur = Reader::from_reader(octets);
    let mut tampon = Vec::new();
    let mut pile: Vec<String> = Vec::new();
    let mut texte = String::new();
    let mut courant: Option<Brut> = None;
    let (mut vus, mut sortie) = (0usize, Vec::new());
    loop {
        match lecteur
            .read_event_into(&mut tampon)
            .map_err(|e| illisible(&e))?
        {
            Event::Start(e) => {
                let nom = e.local_name().as_ref().to_string();
                if nom == "situationRecord" {
                    let mut b = Brut::default();
                    for a in e.attributes().flatten() {
                        let valeur = a.value.to_string();
                        match a.key.as_ref() {
                            "id" => b.id = valeur,
                            "xsi:type" => {
                                b.nature =
                                    valeur.rsplit(':').next().unwrap_or_default().to_string();
                            }
                            _ => {}
                        }
                    }
                    vus += 1;
                    courant = Some(b);
                }
                pile.push(nom);
                texte.clear();
            }
            Event::Text(t) => texte.push_str(&t.xml10_content()),
            Event::End(_) => {
                let nom = pile.pop().unwrap_or_default();
                if nom == "situationRecord" {
                    sortie.extend(courant.take().and_then(|b| nettoyer(b, maintenant)));
                } else if let Some(b) = courant.as_mut() {
                    ranger(b, &pile, &nom, texte.trim());
                }
                texte.clear();
            }
            Event::Eof => break,
            _ => {}
        }
        tampon.clear();
    }
    if vus == 0 {
        return Err("aucun évènement dans le flux Bison Futé".into());
    }
    Ok(sortie)
}

fn ranger(b: &mut Brut, pile: &[String], nom: &str, texte: &str) {
    let parent = pile.last().map(String::as_str).unwrap_or_default();
    let dans = |balise: &str| pile.iter().any(|p| p == balise);
    if dans("validPeriod") {
        let lue = match (nom, texte.to_lowercase().as_str()) {
            (_, "") => return,
            ("value", "uniquement de jour") => Periode::Jour,
            ("value", "uniquement de nuit") => Periode::Nuit,
            _ => {
                b.incomprise = true;
                return;
            }
        };
        b.incomprise |= b.periode.is_some_and(|p| p != lue);
        b.periode = Some(lue);
        return;
    }
    if dans("exceptionPeriod") {
        if nom == "value" && texte.to_lowercase() == "week-end et jours fériés" {
            b.hors_repos = true;
        } else if !texte.is_empty() {
            b.incomprise = true;
        }
        return;
    }
    match nom {
        "validPeriod" | "exceptionPeriod" => {
            b.incomprise |= b.periode.is_none();
        }
        "carriageway" => b.bretelle = texte.to_lowercase().contains("sliproad"),
        "validityStatus" => b.statut = texte.to_string(),
        "overallStartTime" => b.debut = instant(texte),
        "overallEndTime" => b.fin = instant(texte),
        "situationRecordVersionTime" => b.version = instant(texte),
        "temporarySpeedLimit" => {
            b.kmh = texte
                .parse::<f64>()
                .ok()
                .filter(|k| LIMITES_KMH.contains(k))
                .map(|k| k.round() as i16);
        }
        "tpegDirection" => b.deux_sens = texte == "bothWays",
        "queueLength" => b.longueur = texte.parse::<f64>().ok().map(|l| l.round() as i32),
        "latitude" => b.lat = texte.parse().ok(),
        "longitude" => {
            let Some(p) = b
                .lat
                .take()
                .zip(texte.parse().ok())
                .map(|(lat, lon)| Point::new(lat, lon))
            else {
                return;
            };
            let place = match pile.iter().rev().nth(1).map(String::as_str) {
                Some("from") => &mut b.de,
                Some("to") => &mut b.vers,
                Some("point") => &mut b.seul,
                _ => return,
            };
            place.get_or_insert(p);
        }
        "value" => b.valeur = texte.to_string(),
        "tpegOtherPointDescriptorType" if texte == "linkName" && b.route.is_empty() => {
            b.route = std::mem::take(&mut b.valeur);
        }
        _ if parent == "situationRecord"
            && (nom.ends_with("Type") || nom.ends_with("ManagementType")) =>
        {
            b.precision = texte.to_string();
        }
        _ => {}
    }
}

pub async fn tracer(valhalla: &Client, liste: &mut [Incident]) {
    for i in liste
        .iter_mut()
        .filter(|i| matches!(i.genre, "limitation" | "fermeture"))
    {
        let Some(fin) = i.fin_point else { continue };
        let lieux = [i.point, fin].map(|point| Lieu { point, arret: true });
        let Ok(it) = valhalla.itineraire(&lieux, &Options::default()).await else {
            continue;
        };
        if it.distance_m() <= distance_m(i.point, fin) * DETOUR_MAX + 200.0 {
            i.longueur_m = Some(it.distance_m().round() as i32);
            i.geometrie = Some(encoder_polyline6(&simplifier(&it.points, 5.0)));
        }
    }
}

pub async fn enregistrer(pool: &PgPool, liste: Vec<Incident>) -> Result<usize, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM alerte_incidents")
        .execute(&mut *tx)
        .await?;
    for lot in liste.chunks(LOT) {
        sqlx::query(
            "INSERT INTO alerte_incidents (id, genre, titre, route, lat, lon, cap, longueur_m, debut_at, fin_at, kmh, geometrie)
             SELECT id, genre, titre, route, lat, lon, cap, longueur, debut::timestamptz, fin::timestamptz, kmh, geometrie
             FROM UNNEST($1::text[], $2::text[], $3::text[], $4::text[], $5::float8[], $6::float8[],
                         $7::smallint[], $8::int[], $9::text[], $10::text[], $11::smallint[], $12::text[])
                  AS t(id, genre, titre, route, lat, lon, cap, longueur, debut, fin, kmh, geometrie)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(lot.iter().map(|i| i.id.clone()).collect::<Vec<_>>())
        .bind(lot.iter().map(|i| i.genre).collect::<Vec<_>>())
        .bind(lot.iter().map(|i| i.titre.clone()).collect::<Vec<_>>())
        .bind(lot.iter().map(|i| i.route.clone()).collect::<Vec<_>>())
        .bind(lot.iter().map(|i| i.point.lat).collect::<Vec<_>>())
        .bind(lot.iter().map(|i| i.point.lon).collect::<Vec<_>>())
        .bind(lot.iter().map(|i| i.cap).collect::<Vec<_>>())
        .bind(lot.iter().map(|i| i.longueur_m).collect::<Vec<_>>())
        .bind(lot.iter().map(|i| heure::rfc3339(i.debut)).collect::<Vec<_>>())
        .bind(lot.iter().map(|i| i.fin.map(heure::rfc3339)).collect::<Vec<_>>())
        .bind(lot.iter().map(|i| i.kmh).collect::<Vec<_>>())
        .bind(lot.iter().map(|i| i.geometrie.clone()).collect::<Vec<_>>())
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(liste.len())
}

#[cfg(test)]
pub mod tests {
    use super::*;

    fn evenement(id: &str, nature: &str, fin: &str, position: &str, precision: &str) -> String {
        format!(
            r#"<ns2:situationRecord xsi:type="ns2:{nature}" id="{id}" version="1">
              <ns2:situationRecordVersionTime>2026-12-22T14:20:00.260+01:00</ns2:situationRecordVersionTime>
              <ns2:validity><ns2:validityStatus>definedByValidityTimeSpec</ns2:validityStatus><ns2:validityTimeSpecification>
              <ns2:overallStartTime>2026-12-22T13:49:00.479+01:00</ns2:overallStartTime>{fin}</ns2:validityTimeSpecification></ns2:validity>
              <ns2:generalPublicComment><ns2:comment><ns2:values><ns2:value>Contrôle de gendarmerie</ns2:value></ns2:values></ns2:comment></ns2:generalPublicComment>
              <ns2:groupOfLocations>{position}</ns2:groupOfLocations>{precision}</ns2:situationRecord>"#
        )
    }

    fn sommet(balise: &str, lat: f64, lon: f64) -> String {
        format!(
            "<ns2:{balise}><ns2:pointCoordinates><ns2:latitude>{lat}</ns2:latitude><ns2:longitude>{lon}</ns2:longitude></ns2:pointCoordinates>\
             <ns2:name><ns2:descriptor><ns2:values><ns2:value>Bron</ns2:value></ns2:values></ns2:descriptor><ns2:tpegOtherPointDescriptorType>townName</ns2:tpegOtherPointDescriptorType></ns2:name>\
             <ns2:name><ns2:descriptor><ns2:values><ns2:value>A43</ns2:value></ns2:values></ns2:descriptor><ns2:tpegOtherPointDescriptorType>linkName</ns2:tpegOtherPointDescriptorType></ns2:name></ns2:{balise}>"
        )
    }

    pub fn flux() -> String {
        let troncon = format!(
            "<ns2:tpegLinearLocation>{}{}</ns2:tpegLinearLocation>",
            sommet("to", 45.728745, 4.900226),
            sommet("from", 45.725224, 4.9230633)
        );
        let point = format!(
            "<ns2:tpegPointLocation>{}</ns2:tpegPointLocation>",
            sommet("point", 44.8, 3.2)
        );
        let termine = "<ns2:overallEndTime>2026-12-22T14:00:00+01:00</ns2:overallEndTime>";
        let maintenant = Utc::now().to_rfc3339();
        [
            r#"<?xml version="1.0"?><soap:Envelope xmlns:soap="s" xmlns:ns2="d" xmlns:xsi="x"><soap:Body>"#.to_string(),
            evenement("bouchon", "AbnormalTraffic", "", &troncon, "<ns2:abnormalTrafficType>queuingTraffic</ns2:abnormalTrafficType><ns2:queueLength>1820</ns2:queueLength>")
                .replace("2026-12-22T14:20:00.260+01:00", &maintenant),
            evenement("accident", "Accident", "", &point, "<ns2:accidentType>accident</ns2:accidentType>")
                .replace("2026-12-22T14:20:00.260+01:00", &maintenant),
            evenement("fini", "MaintenanceWorks", termine, &point, ""),
            evenement("poids", "RoadOrCarriagewayOrLaneManagement", "", &point,
                "<ns2:roadOrCarriagewayOrLaneManagementType>weightRestrictionInOperation</ns2:roadOrCarriagewayOrLaneManagementType>"),
            evenement("vitesse", "SpeedManagement", "",
                &troncon.replace("<ns2:tpegLinearLocation>", "<ns2:tpegLinearLocation><ns2:tpegDirection>bothWays</ns2:tpegDirection>"),
                "<ns2:speedManagementType>speedRestrictionInOperation</ns2:speedManagementType><ns2:temporarySpeedLimit>70.0</ns2:temporarySpeedLimit>"),
            evenement("police", "AuthorityOperation", "", &point,
                "<ns2:authorityOperationType>policeCheckPoint</ns2:authorityOperationType>"),
            "</soap:Body></soap:Envelope>".to_string(),
        ]
        .concat()
    }

    #[test]
    fn seuls_les_evenements_utiles_et_en_cours() {
        let l = lire(flux().as_bytes(), Utc::now()).unwrap();
        assert_eq!(l.len(), 3);
        assert_eq!(
            (l[0].genre, l[0].titre.as_str(), l[0].route.as_str()),
            ("bouchon", "Bouchon", "A43")
        );
        assert_eq!(l[0].point, Point::new(45.725224, 4.9230633));
        assert_eq!((l[0].cap, l[0].longueur_m), (Some(282), Some(1820)));
        assert_eq!((l[1].genre, l[1].cap), ("accident", None));
        assert_eq!(
            (l[2].genre, l[2].titre.as_str(), l[2].kmh, l[2].cap),
            ("limitation", "Limitation à 70 km/h", Some(70), None)
        );
        assert!(l[2].fin_point.is_some());
        assert!(!format!("{l:?}").contains("gendarmerie"));
        assert!(lire(b"<vide/>", Utc::now()).is_err());
        let vieux = Utc::now() + TimeDelta::hours(30);
        let restants = lire(flux().as_bytes(), vieux).unwrap();
        assert_eq!(
            restants.iter().map(|i| i.genre).collect::<Vec<_>>(),
            ["limitation"]
        );
    }

    fn t(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    fn periodique(precision: &str, bornes: [&str; 2], periode: &str) -> String {
        let nature = if precision.contains("Speed") {
            "SpeedManagement"
        } else {
            "RoadOrCarriagewayOrLaneManagement"
        };
        let point = sommet("point", 44.8, 3.2);
        evenement(
            "p",
            nature,
            &format!(
                "<ns2:overallEndTime>{}</ns2:overallEndTime>{periode}",
                bornes[1]
            ),
            &point,
            precision,
        )
        .replace("2026-12-22T13:49:00.479+01:00", bornes[0])
    }

    fn nommee(balise: &str, nom: &str) -> String {
        format!(
            r#"<ns2:{balise}><ns2:periodName><ns2:values><ns2:value lang="FR">{nom}</ns2:value></ns2:values></ns2:periodName></ns2:{balise}>"#
        )
    }

    const FERMEE: &str = "<ns2:roadOrCarriagewayOrLaneManagementType>roadClosed</ns2:roadOrCarriagewayOrLaneManagementType>";
    const VITESSE: &str = "<ns2:speedManagementType>speedRestrictionInOperation</ns2:speedManagementType><ns2:temporarySpeedLimit>50</ns2:temporarySpeedLimit>";
    const ALTERNAT: &str = "<ns2:roadOrCarriagewayOrLaneManagementType>singleAlternateLineTraffic</ns2:roadOrCarriagewayOrLaneManagementType>";

    fn en_cours(xml: &str, quand: &str) -> bool {
        lire(xml.as_bytes(), t(quand))
            .unwrap()
            .iter()
            .any(|i| i.debut <= t(quand) && i.fin.is_none_or(|f| f > t(quand)))
    }

    #[test]
    fn fermee_uniquement_de_nuit() {
        let bornes = ["2027-01-13T20:30:00+01:00", "2027-01-15T06:00:00+01:00"];
        let nuit = periodique(FERMEE, bornes, &nommee("validPeriod", "Uniquement de nuit"));
        for (quand, fermee) in [
            ("2027-01-13T20:00:00+01:00", false),
            ("2027-01-13T23:00:00+01:00", true),
            ("2027-01-14T05:59:00+01:00", true),
            ("2027-01-14T06:00:00+01:00", false),
            ("2027-01-14T12:00:00+01:00", false),
            ("2027-01-14T20:30:00+01:00", true),
            ("2027-01-15T06:30:00+01:00", false),
        ] {
            assert_eq!(en_cours(&nuit, quand), fermee, "{quand}");
        }
        let l = lire(nuit.as_bytes(), t("2027-01-14T01:00:00+01:00")).unwrap();
        assert_eq!(l[0].fin, Some(t("2027-01-14T06:00:00+01:00")));
        assert_eq!(l[0].route, "A43");
        let large = periodique(
            FERMEE,
            ["2027-01-13T14:00:00+01:00", "2027-01-20T12:00:00+01:00"],
            &nommee("validPeriod", "Uniquement de nuit"),
        );
        assert!(!en_cours(&large, "2027-01-14T15:00:00+01:00"));
        assert!(en_cours(&large, "2027-01-14T22:00:00+01:00"));
    }

    #[test]
    fn de_jour_hors_week_end_et_feries() {
        let bornes = ["2027-04-26T08:00:00+02:00", "2027-07-02T17:00:00+02:00"];
        let jour = nommee("validPeriod", "Uniquement de jour");
        let repos = nommee("exceptionPeriod", "week-end et jours fériés");
        let xml = periodique(VITESSE, bornes, &format!("{jour}{repos}"));
        for (quand, active) in [
            ("2027-04-30T12:00:00+02:00", true),
            ("2027-04-30T23:00:00+02:00", false),
            ("2027-05-01T12:00:00+02:00", false),
            ("2027-05-02T12:00:00+02:00", false),
            ("2027-05-03T12:00:00+02:00", true),
            ("2027-05-06T12:00:00+02:00", false),
            ("2027-05-17T12:00:00+02:00", false),
        ] {
            assert_eq!(en_cours(&xml, quand), active, "{quand}");
        }
        assert!(en_cours(
            &periodique(VITESSE, bornes, &jour),
            "2027-05-01T12:00:00+02:00"
        ));
    }

    #[test]
    fn periode_non_comprise_ne_ferme_jamais() {
        let bornes = ["2027-01-13T20:30:00+01:00", "2027-01-15T06:00:00+01:00"];
        let midi = "2027-01-14T12:00:00+01:00";
        let nuit = nommee("validPeriod", "Uniquement de nuit");
        for periode in [
            nommee("validPeriod", "Une semaine sur deux"),
            nommee("exceptionPeriod", "week-end et jours fériés"),
            format!("{nuit}{}", nommee("exceptionPeriod", "sauf riverains")),
            format!("{nuit}{}", nommee("validPeriod", "Uniquement de jour")),
            "<ns2:validPeriod></ns2:validPeriod>".into(),
            "<ns2:validPeriod><ns2:recurringTimePeriodOfDay><ns2:startTimeOfPeriod>21:00:00</ns2:startTimeOfPeriod></ns2:recurringTimePeriodOfDay></ns2:validPeriod>".into(),
        ] {
            for precision in [FERMEE, VITESSE] {
                let xml = periodique(precision, bornes, &periode);
                for quand in [midi, "2027-01-14T01:00:00+01:00"] {
                    assert!(!en_cours(&xml, quand), "{periode}");
                }
            }
            assert!(en_cours(&periodique(ALTERNAT, bornes, &periode), midi));
        }
        assert!(en_cours(&periodique(FERMEE, bornes, ""), midi));
    }

    #[test]
    fn bretelle_fermee_n_est_pas_la_route() {
        let bornes = ["2027-01-13T20:30:00+01:00", "2027-01-15T06:00:00+01:00"];
        let midi = t("2027-01-14T12:00:00+01:00");
        let lire_sur = |precision: &str, voie: &str| {
            let xml = periodique(precision, bornes, "").replace(
                "<ns2:groupOfLocations>",
                &format!("<ns2:groupOfLocations><ns2:carriageway>{voie}</ns2:carriageway>"),
            );
            let l = lire(xml.as_bytes(), midi).unwrap();
            l.first().map(|i| (i.genre, i.titre.clone()))
        };
        for voie in ["slipRoads", "exitSlipRoad", "entrySlipRoad"] {
            assert_eq!(
                lire_sur(FERMEE, voie),
                Some(("voie_fermee", "Bretelle fermée".into()))
            );
            assert_eq!(lire_sur(VITESSE, voie), None);
        }
        assert_eq!(
            lire_sur(FERMEE, "mainCarriageway").map(|x| x.0),
            Some("fermeture")
        );
    }
}
