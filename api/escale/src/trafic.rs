use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use chrono::{DateTime, TimeDelta, Utc};
use futures_util::future::join_all;
use quick_xml::{Reader, events::Event};
use serde_json::{Value, json};
use tokio::sync::watch;

use crate::{
    geo::{Point, Trace, cap, depuis_lambert93, distance_m},
    import::carburants::instant,
};

const VALIDITE: Duration = Duration::from_secs(120);
const PEREMPTION: Duration = Duration::from_secs(900);
const REPOS_APRES_ECHEC: Duration = Duration::from_secs(60);
const VALIDITE_REPERES: Duration = Duration::from_secs(24 * 3600);
const MESURE_MAX: TimeDelta = TimeDelta::minutes(15);
const REPONSE_MAX: usize = 32 << 20;
const PORTEE_M: f64 = 200_000.0;
const COULOIR_M: f64 = 30.0;
const COULOIR_POINT_M: f64 = 15.0;
const COMMUN_M: f64 = 150.0;
const PAS_M: f64 = 100.0;
const FERMETURE_S: i64 = 3600;
const EXCLUSIONS_MAX: usize = 50;
const ABORDS_M: f64 = 500.0;
const ECART_REPERES_MAX: u16 = 3;
const LIBRE_KMH: f64 = 90.0;
const DENSE_KMH: f64 = 60.0;
const SATURE_KMH: f64 = 25.0;
const TRAFICOLOR: &str = "TRAFICOLOR-DIR/";
const STATIONS: &str = "QTV-DIR/refDir.csv";
const DEBITS: &str = "QTV-DIR/qtvDir.xml";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Etat {
    Absent,
    Ancien,
    Frais,
}

impl Etat {
    pub fn code(self) -> &'static str {
        match self {
            Etat::Frais => "fraiche",
            Etat::Ancien => "ancienne",
            Etat::Absent => "absente",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Niveau {
    Fluide,
    Dense,
    Sature,
}

type Cote = (String, u8, char);
type Date<T> = Option<(Instant, Arc<T>)>;

#[derive(Default)]
struct Reperes {
    bornes: HashMap<Cote, BTreeMap<u16, Point>>,
    stations: HashMap<String, Troncon>,
}

#[derive(Clone, Debug)]
struct Troncon {
    id: String,
    route: String,
    points: Vec<Point>,
    niveau: Niveau,
}

#[derive(Default)]
struct Releve {
    bouchons: Arc<Vec<Value>>,
    suivis: Vec<Trace>,
}

#[derive(Default)]
struct Cellule {
    lu: Date<Releve>,
    echec: Option<Instant>,
    en_cours: Option<watch::Receiver<()>>,
}

impl Cellule {
    fn age(&self) -> Duration {
        self.lu
            .as_ref()
            .map_or(Duration::MAX, |(quand, _)| quand.elapsed())
    }

    fn en_echec(&self) -> bool {
        self.echec.is_some_and(|e| e.elapsed() < REPOS_APRES_ECHEC)
    }

    fn telechargement(&self) -> Option<watch::Receiver<()>> {
        self.en_cours
            .clone()
            .filter(|fin| fin.has_changed().is_ok())
    }
}

#[derive(Clone)]
pub struct Trafic {
    url: String,
    reperes_url: String,
    http: reqwest::Client,
    cellule: Arc<Mutex<Cellule>>,
    reperes: Arc<Mutex<Date<Reperes>>>,
}

fn verrou<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn sommet(v: &Value) -> Option<Point> {
    Some(Point::new(v[1].as_f64()?, v[0].as_f64()?))
}

fn nombre(texte: &str) -> Option<f64> {
    texte.trim().replace(',', ".").parse().ok()
}

fn lire_bornes(csv: &str) -> HashMap<Cote, BTreeMap<u16, Point>> {
    let mut bornes: HashMap<Cote, BTreeMap<u16, Point>> = HashMap::new();
    for ligne in csv.lines() {
        let c: Vec<&str> = ligne.trim_end().split(';').collect();
        let [_, route, departement, _, pr, _, _, x, y, _, cote] = c[..] else {
            continue;
        };
        if let (Ok(departement), Ok(pr), Some(x), Some(y), Some(cote)) = (
            departement.parse(),
            pr.parse(),
            nombre(x),
            nombre(y),
            cote.chars().next(),
        ) {
            bornes
                .entry((route.to_string(), departement, cote))
                .or_default()
                .insert(pr, depuis_lambert93(x, y));
        }
    }
    bornes
}

fn lire_stations(csv: &str) -> HashMap<String, Troncon> {
    csv.lines()
        .filter_map(|ligne| {
            let c: Vec<&str> = ligne.trim_end().split(';').collect();
            let depuis_la_fin = |n: usize| c.get(c.len().checked_sub(n)?).copied();
            let coordonnee = |n: usize| depuis_la_fin(n).and_then(nombre);
            let lieu = |x, y| Some(depuis_lambert93(coordonnee(x)?, coordonnee(y)?));
            let mut points = vec![lieu(5, 4)?, lieu(3, 2)?];
            if distance_m(points[0], points[1]) < PAS_M {
                return None;
            }
            match depuis_la_fin(15)?.chars().last()? {
                'D' => {}
                'G' => points.reverse(),
                _ => return None,
            }
            let id = c[0].to_string();
            Some((
                id.clone(),
                Troncon {
                    id,
                    route: depuis_la_fin(16)?.to_string(),
                    points,
                    niveau: Niveau::Fluide,
                },
            ))
        })
        .collect()
}

fn parcourir(octets: &[u8], mut lue: impl FnMut(&str, &str, &str)) -> Result<(), String> {
    let mut lecteur = Reader::from_reader(octets);
    let mut tampon = Vec::new();
    let (mut id, mut texte) = (String::new(), String::new());
    loop {
        match lecteur
            .read_event_into(&mut tampon)
            .map_err(|e| format!("XML illisible : {e}"))?
        {
            Event::Start(e) | Event::Empty(e) => {
                if e.local_name().as_ref() == "measurementSiteReference" {
                    id = e
                        .attributes()
                        .flatten()
                        .find(|a| a.key.as_ref() == "id")
                        .map(|a| a.value.to_string())
                        .unwrap_or_default();
                }
                texte.clear();
            }
            Event::Text(t) => texte.push_str(&t.xml10_content()),
            Event::End(e) => {
                lue(&id, e.local_name().as_ref(), texte.trim());
                texte.clear();
            }
            Event::Eof => return Ok(()),
            _ => {}
        }
        tampon.clear();
    }
}

fn lire_etats(
    octets: &[u8],
    maintenant: DateTime<Utc>,
) -> Result<Vec<(String, Option<Niveau>)>, String> {
    let mut date: Option<(String, DateTime<Utc>)> = None;
    let mut sortie = Vec::new();
    parcourir(octets, |id, balise, texte| match balise {
        "measurementTimeDefault" => date = instant(texte).map(|t| (id.to_string(), t)),
        "trafficStatusValue" => {
            let recente = date
                .as_ref()
                .is_some_and(|(site, t)| site == id && maintenant - *t < MESURE_MAX);
            let niveau = match texte {
                "freeFlow" => Some(Niveau::Fluide),
                "heavy" => Some(Niveau::Dense),
                "congested" | "impossible" => Some(Niveau::Sature),
                _ => None,
            };
            sortie.push((id.to_string(), niveau.filter(|_| recente)));
        }
        _ => {}
    })?;
    Ok(sortie)
}

fn lire_actives(octets: &[u8]) -> Result<HashSet<String>, String> {
    let mut actives = HashSet::new();
    parcourir(octets, |id, balise, texte| {
        if balise == "vehicleFlowRate" && nombre(texte).is_some_and(|debit| debit > 0.0) {
            actives.insert(id.to_string());
        }
    })?;
    Ok(actives)
}

fn lire_pr(id: &str) -> Option<(Cote, u16)> {
    let (lieu, suite) = id.split_once('T')?;
    let (departement, route) = lieu.split_at_checked(2)?;
    let (pr, reste) = suite.split_once('_')?;
    let cote = reste.chars().last().filter(|c| matches!(c, 'D' | 'G'))?;
    if route.len() != 5 || !route.starts_with(['A', 'N']) {
        return None;
    }
    Some((
        (route.to_string(), departement.parse().ok()?, cote),
        pr.parse().ok()?,
    ))
}

fn troncons(
    etats: Vec<(String, Option<Niveau>)>,
    actives: &HashSet<String>,
    reperes: &Reperes,
) -> Vec<Troncon> {
    let mut sortie = Vec::new();
    let mut cotes: BTreeMap<Cote, BTreeMap<u16, Option<Niveau>>> = BTreeMap::new();
    for (id, niveau) in etats {
        if let Some((cote, pr)) = lire_pr(&id) {
            let connu = cotes.entry(cote).or_default().entry(pr).or_default();
            *connu = niveau.max(*connu);
        } else if actives.contains(&id)
            && let (Some(niveau), Some(t)) = (niveau, reperes.stations.get(&id))
        {
            sortie.push(Troncon {
                niveau,
                ..t.clone()
            });
        }
    }
    for (cote, prs) in cotes {
        let (route, departement, sens) = &cote;
        let Some(bornes) = reperes
            .bornes
            .get(&cote)
            .or_else(|| reperes.bornes.get(&(route.clone(), *departement, 'I')))
        else {
            continue;
        };
        let debut_de_liste = sortie.len();
        let mut fin_du_dernier = None;
        for (&pr, &niveau) in &prs {
            let Some(niveau) = niveau else { continue };
            let fin = prs
                .range(pr + 1..)
                .next()
                .map(|(suivant, _)| *suivant)
                .filter(|suivant| suivant - pr <= ECART_REPERES_MAX)
                .unwrap_or(pr + 1);
            let points: Vec<Point> = bornes.range(pr..=fin).map(|(_, p)| *p).collect();
            if !bornes.contains_key(&pr) || points.len() < 2 {
                continue;
            }
            match sortie.last_mut() {
                Some(t) if fin_du_dernier == Some(pr) && t.niveau == niveau => {
                    t.points.extend(&points[1..]);
                }
                _ => sortie.push(Troncon {
                    id: format!("{departement}{route}-{pr}{sens}"),
                    route: route.clone(),
                    points,
                    niveau,
                }),
            }
            fin_du_dernier = Some(fin);
        }
        if *sens == 'G' {
            for t in &mut sortie[debut_de_liste..] {
                t.points.reverse();
            }
        }
    }
    sortie
}

fn bouchon(t: &Troncon, ligne: &Trace) -> Option<Value> {
    let (titre, kmh) = match t.niveau {
        Niveau::Fluide => return None,
        Niveau::Dense => ("Circulation dense", DENSE_KMH),
        Niveau::Sature => ("Bouchon", SATURE_KMH),
    };
    let longueur_m = ligne.longueur_m();
    let coordonnees: Vec<[f64; 2]> = t.points.iter().map(|p| [p.lon, p.lat]).collect();
    Some(json!({
        "type": "Feature",
        "geometry": {"type": "LineString", "coordinates": coordonnees},
        "properties": {
            "id": format!("e-{}", t.id),
            "genre": "bouchon",
            "titre": titre,
            "route": t.route,
            "cap": cap(t.points[0], t.points[1]).round() as i64 % 360,
            "longueur_m": longueur_m.round() as i64,
            "retard_s": (longueur_m * 3.6 * (1.0 / kmh - 1.0 / LIBRE_KMH)).round() as i64,
            "source": "traficolor",
        },
    }))
}

fn liens(page: &str) -> impl Iterator<Item = &str> {
    page.split("href=\"")
        .skip(1)
        .filter_map(|l| l.split('"').next())
        .filter(|l| !l.contains(['?', ':', '\\']) && !l.starts_with(['/', '.']))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gene {
    pub debut_m: f64,
    pub fin_m: f64,
    pub retard_s: i64,
    pub fermee: bool,
}

fn partie_commune(
    ligne: &Trace,
    route: &Trace,
    deux_sens: bool,
    commun_m: f64,
) -> Option<(f64, f64)> {
    let longueur = ligne.longueur_m();
    if longueur <= 0.0 {
        return None;
    }
    let pas = (longueur / PAS_M).round().clamp(2.0, 40.0) as usize;
    let lieux: Vec<f64> = (0..=pas)
        .map(|i| route.projeter(ligne.point_a(longueur * i as f64 / pas as f64)))
        .filter(|(_, ecart)| *ecart <= COULOIR_M)
        .map(|(m, _)| m)
        .collect();
    let (mut debut_m, mut fin_m) = (*lieux.first()?, *lieux.last()?);
    if deux_sens && fin_m < debut_m {
        (debut_m, fin_m) = (fin_m, debut_m);
    }
    (fin_m - debut_m >= commun_m.min(0.4 * longueur)).then_some((debut_m, fin_m))
}

fn abords(route: &Trace, (so, ne): (Point, Point)) -> Option<(f64, Trace)> {
    let touche = |s: &[Point]| {
        s[0].lat.max(s[1].lat) >= so.lat
            && s[0].lat.min(s[1].lat) <= ne.lat
            && s[0].lon.max(s[1].lon) >= so.lon
            && s[0].lon.min(s[1].lon) <= ne.lon
    };
    let debut = route.points.windows(2).position(touche)?;
    let fin = route.points.windows(2).rposition(touche)?;
    Some((
        route.cumul_m[debut],
        Trace::new(route.points[debut..=fin + 1].to_vec()),
    ))
}

pub fn traverse(zone: &Trace, cap: Option<i16>, route: &Trace) -> bool {
    abords(route, zone.bbox(COULOIR_M))
        .is_some_and(|(_, r)| partie_commune(zone, &r, cap.is_none(), COMMUN_M).is_some())
}

fn gene(incident: &Value, route: &Trace) -> Option<Gene> {
    let p = &incident["properties"];
    let fermee = p["genre"] == "fermeture";
    let retard_s = match p["retard_s"].as_i64() {
        _ if fermee => FERMETURE_S,
        Some(retard) => retard,
        None => return None,
    };
    if incident["geometry"]["type"] == "Point" {
        let (m, ecart) = route.projeter(sommet(&incident["geometry"]["coordinates"])?);
        let sens = cap(route.point_a(m - 10.0), route.point_a(m + 10.0));
        let oppose = p["cap"]
            .as_f64()
            .is_some_and(|c| (c - sens).to_radians().cos() < 0.0);
        return (fermee && !oppose && ecart <= COULOIR_POINT_M).then_some(Gene {
            debut_m: m - 1.0,
            fin_m: m + 1.0,
            retard_s,
            fermee,
        });
    }
    let ligne = Trace::new(
        incident["geometry"]["coordinates"]
            .as_array()?
            .iter()
            .map(sommet)
            .collect::<Option<_>>()?,
    );
    let commun_m = if fermee { COMMUN_M } else { f64::INFINITY };
    let deux_sens = fermee && p["cap"].is_null();
    partie_commune(&ligne, route, deux_sens, commun_m).map(|(debut_m, fin_m)| Gene {
        debut_m,
        fin_m,
        retard_s,
        fermee,
    })
}

pub fn exclusions(genes: &[Gene], route: &Trace) -> Vec<Point> {
    let mut genes: Vec<&Gene> = genes.iter().collect();
    genes.sort_by_key(|g| std::cmp::Reverse(g.retard_s));
    genes
        .iter()
        .flat_map(|g| {
            let debut = g.debut_m.max(ABORDS_M);
            let fin = g.fin_m.min(route.longueur_m() - ABORDS_M);
            let pas = ((fin - debut) / 1000.0).ceil().max(1.0);
            (0..pas as usize)
                .map(move |i| debut + (fin - debut) * (i as f64 + 0.5) / pas)
                .filter(move |_| fin > debut)
        })
        .take(EXCLUSIONS_MAX)
        .map(|m| route.point_a(m))
        .collect()
}

impl Trafic {
    pub fn new(url: &str, reperes_url: &str, prives: bool) -> Self {
        Self {
            url: url.to_string(),
            reperes_url: reperes_url.to_string(),
            http: commun::http::client_public(Duration::from_secs(20), prives),
            cellule: Arc::default(),
            reperes: Arc::default(),
        }
    }

    pub fn actif(&self) -> bool {
        !self.url.is_empty() && !self.reperes_url.is_empty()
    }

    pub async fn genes(
        &self,
        route: &Trace,
        fermetures: &[Value],
        patience: &mut Duration,
    ) -> (Etat, Vec<Gene>) {
        let proche = Trace::new(route.couper(0.0, PORTEE_M));
        let (etat, releve) = self.releve(Some(patience)).await;
        let genes = releve
            .bouchons
            .iter()
            .filter_map(|i| gene(i, &proche))
            .chain(fermetures.iter().filter_map(|f| gene(f, route)))
            .collect();
        (etat, genes)
    }

    pub fn json(&self, etat: Etat, route: &Trace) -> Value {
        let suivi_m = if etat == Etat::Absent {
            0.0
        } else {
            self.suivi_m(route)
        };
        json!({"etat": etat.code(), "active": self.actif(), "verifie_m": suivi_m.round() as i64})
    }

    fn suivi_m(&self, route: &Trace) -> f64 {
        let Some((_, releve)) = verrou(&self.cellule).lu.clone() else {
            return 0.0;
        };
        let proche = Trace::new(route.couper(0.0, PORTEE_M));
        let mut parts: Vec<(f64, f64)> = releve
            .suivis
            .iter()
            .filter_map(|t| {
                let (depart, r) = abords(&proche, t.bbox(COULOIR_M))?;
                let (debut, fin) = partie_commune(t, &r, false, COMMUN_M)?;
                Some((depart + debut, depart + fin))
            })
            .collect();
        parts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut total, mut vu) = (0.0, 0.0f64);
        for (debut, fin) in parts {
            total += (fin - debut.max(vu)).max(0.0);
            vu = vu.max(fin);
        }
        total
    }

    pub async fn dans(&self) -> (Etat, Arc<Vec<Value>>) {
        let (etat, releve) = self.releve(None).await;
        (etat, releve.bouchons.clone())
    }

    async fn telecharger(&self, url: &str) -> Result<String, String> {
        let reponse = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|e| commun::http::cause(&e))?;
        if !reponse.status().is_success() {
            return Err(format!("statut {}", reponse.status().as_u16()));
        }
        crate::import::lire_borne(reponse, REPONSE_MAX)
            .await
            .map(|o| String::from_utf8_lossy(&o).into_owned())
            .ok_or_else(|| "réponse interrompue ou trop lourde".into())
    }

    async fn reperes(&self) -> Result<Arc<Reperes>, String> {
        let connus = verrou(&self.reperes).clone();
        if let Some((quand, r)) = &connus
            && quand.elapsed() < VALIDITE_REPERES
        {
            return Ok(r.clone());
        }
        let stations_url = format!("{}{STATIONS}", self.url);
        let lus = tokio::try_join!(
            self.telecharger(&self.reperes_url),
            self.telecharger(&stations_url)
        );
        let reperes = lus.map(|(bornes, stations)| Reperes {
            bornes: lire_bornes(&bornes),
            stations: lire_stations(&stations),
        });
        match (reperes, connus) {
            (Ok(r), _) if !r.bornes.is_empty() => {
                let r = Arc::new(r);
                *verrou(&self.reperes) = Some((Instant::now(), r.clone()));
                Ok(r)
            }
            (_, Some((_, r))) => Ok(r),
            (Ok(_), None) => Err("repères routiers vides".into()),
            (Err(e), None) => Err(format!("repères routiers : {e}")),
        }
    }

    async fn reseau(&self, dossier: &str) -> Result<Vec<(String, Option<Niveau>)>, String> {
        let base = format!("{}{TRAFICOLOR}{dossier}", self.url);
        let page = self.telecharger(&base).await?;
        let Some(fichier) = liens(&page).filter(|l| l.ends_with(".xml")).max() else {
            return Ok(Vec::new());
        };
        let xml = self.telecharger(&format!("{base}{fichier}")).await?;
        lire_etats(xml.as_bytes(), Utc::now())
    }

    async fn relever(&self) -> Result<Releve, String> {
        let reperes = self.reperes().await?;
        let page = self
            .telecharger(&format!("{}{TRAFICOLOR}", self.url))
            .await?;
        let dossiers: Vec<&str> = liens(&page).filter(|l| l.ends_with('/')).collect();
        let debits_url = format!("{}{DEBITS}", self.url);
        let (lus, debits) = tokio::join!(
            join_all(dossiers.iter().map(|d| self.reseau(d))),
            self.telecharger(&debits_url)
        );
        let actives = debits
            .and_then(|x| lire_actives(x.as_bytes()))
            .unwrap_or_else(|e| {
                tracing::warn!("escale : trafic, débits : {e}");
                HashSet::new()
            });
        let mut etats = Vec::new();
        for (dossier, lu) in dossiers.iter().zip(lus) {
            match lu {
                Ok(e) => etats.extend(e),
                Err(e) => tracing::warn!("escale : trafic {dossier} : {e}"),
            }
        }
        let troncons = troncons(etats, &actives, &reperes);
        if troncons.is_empty() {
            return Err("aucune route suivie".into());
        }
        let suivis: Vec<Trace> = troncons
            .iter()
            .map(|t| Trace::new(t.points.clone()))
            .collect();
        let bouchons = troncons
            .iter()
            .zip(&suivis)
            .filter_map(|(t, ligne)| bouchon(t, ligne))
            .collect();
        Ok(Releve {
            bouchons: Arc::new(bouchons),
            suivis,
        })
    }

    async fn rafraichir(&self) {
        let lu = self.relever().await;
        let mut cellule = verrou(&self.cellule);
        match lu {
            Ok(releve) => {
                cellule.lu = Some((Instant::now(), Arc::new(releve)));
                cellule.echec = None;
            }
            Err(e) => {
                tracing::warn!("escale : trafic Bison Futé : {e}");
                cellule.echec = Some(Instant::now());
            }
        }
    }

    fn demander(&self) -> Option<watch::Receiver<()>> {
        let mut cellule = verrou(&self.cellule);
        if cellule.age() < VALIDITE || cellule.en_echec() {
            return None;
        }
        Some(cellule.telechargement().unwrap_or_else(|| {
            let (fin, attente) = watch::channel(());
            let trafic = self.clone();
            tokio::spawn(async move {
                trafic.rafraichir().await;
                drop(fin);
            });
            cellule.en_cours = Some(attente.clone());
            attente
        }))
    }

    async fn releve(&self, patience: Option<&mut Duration>) -> (Etat, Arc<Releve>) {
        if !self.actif() {
            return (Etat::Absent, Arc::default());
        }
        if let Some(mut attente) = self.demander() {
            if let Some(patience) = patience {
                let debut = Instant::now();
                tokio::time::timeout(*patience, attente.changed())
                    .await
                    .ok();
                *patience = patience.saturating_sub(debut.elapsed());
            } else {
                attente.changed().await.ok();
            }
        }
        match &verrou(&self.cellule).lu {
            Some((quand, r)) if quand.elapsed() < VALIDITE => (Etat::Frais, r.clone()),
            Some((quand, r)) if quand.elapsed() < PEREMPTION => (Etat::Ancien, r.clone()),
            _ => (Etat::Absent, Arc::default()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use axum::{Router, http::StatusCode};

    use super::*;

    const BORNES: &str = "\u{feff}DateReferentiel;Route;Département PR;Concession PR;PR;Abs PR;Abs cumulée;X;Y;Z;Coté\r
01/01/2026;N0136;35;N;3;0;3147;357432,3975;6788188,052;0;D\r
01/01/2026;N0136;35;N;4;0;4154;356609,1624;6787607,015;0;D\r
01/01/2026;N0136;35;N;5;0;5154;355800,0;6787020,0;0;D\r
01/01/2026;N0136;35;N;6;0;6154;355000,0;6786430,0;0;D\r
01/01/2026;N0136;35;N;3;0;3615;357439,0992;6788177,412;0;G\r
01/01/2026;N0136;35;N;4;0;4620;356616,4862;6787597,195;0;G\r
01/01/2026;N0136;35;N;abc;0;;;;0;G\r
";
    const STATIONS_CSV: &str = "code_pme;source;source_2;code_insee_commune;axe;pr_debut;abscisse_debut;pr_fin;abscisse_fin;sens_gestionnaire;sens_cardinal;sens_migratoire;sens_giratoire;longueur;nb_voies;x_deb;y_deb;x_fin;y_fin;code_traficolor
MB631.B8;DIRSO;733131555;A620;31PR1G;751;31PR2G;604;1;SUD_NORD;W;INTERIEUR;834;0;572626.2;6284049.5;572552.9;6283075.0;TO31
MB631.B9;DIRSO;733131555;A620;31PR1G;751;31PR2G;604;1;SUD_NORD;W;INTERIEUR;834;0;572626.2;6284049.5;572552.9;6283075.0;TO31
MWF29.F2;DIRO;532929075;N0012;65;800;;;2;;;;0;2;;;;;
";

    fn xml(sites: &[(&str, &str)], quand: DateTime<Utc>) -> String {
        let sites: String = sites
            .iter()
            .map(|(id, etat)| {
                format!(
                    r#"<siteMeasurements><measurementSiteReference targetClass="MeasurementSiteRecord" id="{id}" version="1.0"/>
                    <measurementTimeDefault>{}</measurementTimeDefault><measuredValue index="0"><measuredValue><basicData><trafficStatus>
                    <trafficStatusValue>{etat}</trafficStatusValue></trafficStatus></basicData></measuredValue></measuredValue></siteMeasurements>"#,
                    quand.to_rfc3339()
                )
            })
            .collect();
        format!(r#"<?xml version="1.0"?><d2LogicalModel xmlns="d">{sites}</d2LogicalModel>"#)
    }

    fn reperes() -> Reperes {
        Reperes {
            bornes: lire_bornes(BORNES),
            stations: lire_stations(STATIONS_CSV),
        }
    }

    #[test]
    fn bouchons_places_par_borne_et_par_station() {
        let maintenant = Utc::now();
        let etats = |sites: &[(&str, &str)]| {
            lire_etats(xml(sites, maintenant).as_bytes(), maintenant).unwrap()
        };
        let debits = r#"<d><m><measurementSiteReference id="MB631.B8"/><vehicleFlowRate>270</vehicleFlowRate></m>
            <m><measurementSiteReference id="MB631.B9"/><vehicleFlowRate>0</vehicleFlowRate></m></d>"#;
        let actives = lire_actives(debits.as_bytes()).unwrap();
        let lus = troncons(
            etats(&[
                ("35N0136T003_09D", "heavy"),
                ("35N0136T004_00D", "freeFlow"),
                ("35N0136T004_08D", "heavy"),
                ("35N0136T005_03D", "congested"),
                ("35N0136T003_02G", "congested"),
                ("35N0136E003_B2D", "congested"),
                ("MB631.B8", "congested"),
                ("MB631.B9", "congested"),
                ("MWF29.F2", "congested"),
            ]),
            &actives,
            &reperes(),
        );
        let resume: Vec<_> = lus
            .iter()
            .map(|t| (t.id.as_str(), t.niveau, t.points.len()))
            .collect();
        assert_eq!(
            resume,
            [
                ("MB631.B8", Niveau::Sature, 2),
                ("35N0136-3D", Niveau::Dense, 3),
                ("35N0136-5D", Niveau::Sature, 2),
                ("35N0136-3G", Niveau::Sature, 2),
            ]
        );
        assert!(
            lus[0].points[1].lat > lus[0].points[0].lat,
            "côté gauche : bornes à rebours"
        );
        assert!(lus[3].points[1].lon > lus[3].points[0].lon);
        assert!(distance_m(lus[1].points[0], Point::new(48.1215, -1.6006)) < 5_000.0);
        let v = bouchon(&lus[3], &Trace::new(lus[3].points.clone())).unwrap();
        let p = &v["properties"];
        assert_eq!(
            (&p["genre"], &p["titre"]),
            (&json!("bouchon"), &json!("Bouchon"))
        );
        assert!(
            (100..=110).contains(&p["retard_s"].as_i64().unwrap()),
            "{p}"
        );
        let inconnus = etats(&[("35N0136T003_09D", "unknown")]);
        assert!(troncons(inconnus, &actives, &reperes()).is_empty());
        let vieux = xml(
            &[("35N0136T003_09D", "heavy")],
            maintenant - TimeDelta::hours(1),
        );
        assert_eq!(lire_etats(vieux.as_bytes(), maintenant).unwrap()[0].1, None);
        assert!(lire_etats(b"<a><b></a>", maintenant).is_err());
    }

    async fn serveur(attente: Duration, statut: StatusCode) -> (Trafic, Arc<AtomicUsize>) {
        let appels = Arc::new(AtomicUsize::new(0));
        let compteur = appels.clone();
        let app = Router::new().fallback(move |uri: axum::http::Uri| {
            let chemin = uri.path().to_string();
            if chemin == "/TRAFICOLOR-DIR/" {
                compteur.fetch_add(1, Ordering::SeqCst);
            }
            async move {
                tokio::time::sleep(attente).await;
                let corps = match chemin.as_str() {
                    "/bornes" => BORNES.to_string(),
                    "/QTV-DIR/refDir.csv" => STATIONS_CSV.to_string(),
                    "/TRAFICOLOR-DIR/" => {
                        r#"<a href="?C=N">N</a><a href="/">P</a><a href="Rennes/">R</a><a href="Vide/">V</a>"#.into()
                    }
                    "/TRAFICOLOR-DIR/Rennes/" => r#"<a href="r_1.xml">1</a><a href="r_2.xml">2</a>"#.into(),
                    "/TRAFICOLOR-DIR/Rennes/r_2.xml" => {
                        xml(&[("35N0136T003_09D", "congested"), ("35N0136T004_01D", "freeFlow")], Utc::now())
                    }
                    _ => String::new(),
                };
                (statut, corps)
            }
        });
        let ecoute = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", ecoute.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(ecoute, app).await.ok() });
        (Trafic::new(&url, &format!("{url}bornes"), true), appels)
    }

    fn route() -> Trace {
        Trace::new(
            (0..=200)
                .map(|i| Point::new(46.1 + f64::from(i) * 0.001, 3.5))
                .collect(),
        )
    }

    #[tokio::test]
    async fn releve_lent_n_attend_pas_et_finit_en_cache() {
        let (trafic, appels) = serveur(Duration::from_millis(100), StatusCode::OK).await;
        let bornes = lire_bornes(BORNES);
        let suivie: Vec<Point> = bornes[&("N0136".to_string(), 35, 'D')]
            .values()
            .copied()
            .collect();
        let route = Trace::new(suivie.clone());
        let mut patience = Duration::from_millis(50);
        for _ in 0..3 {
            assert_eq!(
                trafic.genes(&route, &[], &mut patience).await.0,
                Etat::Absent
            );
        }
        assert_eq!(patience, Duration::ZERO);
        let (etat, bouchons) = trafic.dans().await;
        assert_eq!((etat, bouchons.len()), (Etat::Frais, 1));
        let (etat, genes) = trafic.genes(&route, &[], &mut patience).await;
        assert_eq!((etat, genes.len()), (Etat::Frais, 1));
        let v = trafic.json(etat, &route);
        assert!(
            (1_900..2_100).contains(&v["verifie_m"].as_i64().unwrap()),
            "{v}"
        );
        let retour = Trace::new(suivie.into_iter().rev().collect());
        assert!(trafic.genes(&retour, &[], &mut patience).await.1.is_empty());
        assert_eq!(trafic.json(etat, &retour)["verifie_m"], 0, "autre sens");
        assert_eq!(appels.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn echec_retenu() {
        let (trafic, _) = serveur(Duration::ZERO, StatusCode::INTERNAL_SERVER_ERROR).await;
        assert_eq!(trafic.dans().await.0, Etat::Absent);
        assert!(trafic.demander().is_none());
    }

    #[test]
    fn zones_traversees_dans_le_bon_sens() {
        let route = route();
        let zone = |cap, points: &[(f64, f64)]| {
            let points = points.iter().map(|(lat, lon)| Point::new(*lat, *lon));
            traverse(&Trace::new(points.collect()), cap, &route)
        };
        let (nord, sud) = ([(46.2, 3.5), (46.22, 3.5)], [(46.22, 3.5), (46.2, 3.5)]);
        assert!(zone(Some(0), &nord) && zone(None, &nord));
        assert!(!zone(Some(180), &sud) && zone(None, &sud));
        assert!(zone(None, &[(46.2, 3.5), (46.2027, 3.5)]));
        assert!(!zone(None, &[(46.2, 3.49), (46.2, 3.51)]));
        assert!(!zone(None, &[(46.2, 3.501), (46.22, 3.501)]));
        assert!(!zone(None, &[(47.2, 3.5), (47.22, 3.5)]));
    }

    #[test]
    fn fermetures_sur_le_trajet() {
        let route = route();
        let fermeture = |genre: &str, cap: Value, coordonnees: Value| {
            gene(
                &json!({"geometry": {"type": genre, "coordinates": coordonnees},
                    "properties": {"genre": "fermeture", "cap": cap}}),
                &route,
            )
        };
        let nord = json!([[3.5, 46.2], [3.5, 46.21]]);
        let sud = json!([[3.5, 46.21], [3.5, 46.2]]);
        assert!(fermeture("LineString", json!(0), nord).is_some_and(|g| g.fermee));
        assert!(fermeture("LineString", json!(180), sud.clone()).is_none());
        assert!(fermeture("LineString", Value::Null, sud).is_some());
        let bout = json!([[3.5, 46.297], [3.5, 46.4]]);
        assert!(fermeture("LineString", json!(0), bout).is_some());
        let dessus = json!([3.5001, 46.2]);
        assert!(fermeture("Point", json!(10), dessus.clone()).is_some());
        assert!(fermeture("Point", json!(180), dessus.clone()).is_none());
        assert!(fermeture("Point", json!(null), json!([3.5004, 46.2])).is_none());
        let g = fermeture("Point", Value::Null, dessus).unwrap();
        let exclus = exclusions(&[g], &route);
        assert!(exclus.len() == 1 && distance_m(exclus[0], Point::new(46.2, 3.5)) < 5.0);
    }
}
