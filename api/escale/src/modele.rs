use crate::outils::{self as servers, champ};
use chrono::{DateTime, Utc};
use serde_json::{Map, Value, json};
use sqlx::{PgPool, Postgres, Row, Transaction, postgres::PgRow};

use crate::{
    carburant::CARBURANTS,
    geo::{Point, en_france},
    heure::{hhmm, lire_hhmm, rfc3339},
};

pub const ETAPES_MAX: usize = 60;
pub const NUITS_MAX: usize = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypeEtape {
    Depart,
    Arret,
    Passage,
    Nuit,
    Destination,
}

impl TypeEtape {
    pub fn code(self) -> &'static str {
        match self {
            TypeEtape::Depart => "depart",
            TypeEtape::Arret => "arret",
            TypeEtape::Passage => "passage",
            TypeEtape::Nuit => "nuit",
            TypeEtape::Destination => "destination",
        }
    }

    pub fn depuis(s: &str) -> Option<Self> {
        Some(match s {
            "depart" => TypeEtape::Depart,
            "arret" => TypeEtape::Arret,
            "passage" => TypeEtape::Passage,
            "nuit" => TypeEtape::Nuit,
            "destination" => TypeEtape::Destination,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReglesNuit {
    pub heure_limite_min: Option<i16>,
    pub conduite_max_min: Option<i16>,
    pub distance_max_km: Option<i16>,
    pub point: Option<Point>,
    pub rayon_km: i16,
    pub reprise_min: i16,
}

impl Default for ReglesNuit {
    fn default() -> Self {
        Self {
            heure_limite_min: None,
            conduite_max_min: None,
            distance_max_km: None,
            point: None,
            rayon_km: 15,
            reprise_min: 480,
        }
    }
}

impl ReglesNuit {
    pub fn a_une_regle(&self) -> bool {
        self.heure_limite_min.is_some()
            || self.conduite_max_min.is_some()
            || self.distance_max_km.is_some()
            || self.point.is_some()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hebergement {
    pub id: String,
    pub nom: String,
    pub site_web: String,
}

impl Hebergement {
    pub fn json(&self) -> Value {
        json!({"id": self.id, "nom": self.nom, "site_web": self.site_web})
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hotel {
    pub prix_nuit_cents: Option<i32>,
    pub nuits: i16,
    pub lien: String,
}

impl Default for Hotel {
    fn default() -> Self {
        Self {
            prix_nuit_cents: None,
            nuits: 1,
            lien: String::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OptionsJour {
    pub eviter_peages: bool,
    pub eviter_autoroutes: bool,
    pub eviter_ferries: bool,
}

impl OptionsJour {
    pub fn json(&self) -> Value {
        json!({"eviter_peages": self.eviter_peages, "eviter_autoroutes": self.eviter_autoroutes, "eviter_ferries": self.eviter_ferries})
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Etape {
    pub id: Option<String>,
    pub type_: TypeEtape,
    pub nom: String,
    pub point: Option<Point>,
    pub depart_at: Option<DateTime<Utc>>,
    pub duree_min: Option<i16>,
    pub nuit: ReglesNuit,
    pub hebergement: Option<Hebergement>,
    pub hotel: Hotel,
    pub options: OptionsJour,
    pub peage_manuel_cents: Option<i32>,
}

impl Etape {
    pub fn nouvelle(type_: TypeEtape) -> Self {
        Self {
            id: None,
            type_,
            nom: String::new(),
            point: None,
            depart_at: None,
            duree_min: None,
            nuit: ReglesNuit::default(),
            hebergement: None,
            hotel: Hotel::default(),
            options: OptionsJour::default(),
            peage_manuel_cents: None,
        }
    }

    pub fn fixee(&self) -> bool {
        self.type_ == TypeEtape::Nuit && self.point.is_some()
    }

    pub fn json(&self, position: usize) -> Value {
        let n = &self.nuit;
        json!({
            "id": self.id,
            "position": position,
            "type": self.type_.code(),
            "nom": self.nom,
            "lat": self.point.map(|p| p.lat),
            "lon": self.point.map(|p| p.lon),
            "depart_at": self.depart_at.map(rfc3339),
            "duree_min": self.duree_min,
            "nuit": {
                "heure_limite": n.heure_limite_min.map(|m| hhmm(m as u32)),
                "conduite_max_min": n.conduite_max_min,
                "distance_max_km": n.distance_max_km,
                "point": n.point.map(|p| json!({"lat": p.lat, "lon": p.lon})),
                "rayon_km": n.rayon_km,
                "reprise": hhmm(n.reprise_min as u32),
            },
            "hotel": {"prix_nuit_cents": self.hotel.prix_nuit_cents, "nuits": self.hotel.nuits, "lien": self.hotel.lien},
            "options": self.options.json(),
            "peage_manuel_cents": self.peage_manuel_cents,
            "hebergement": self.hebergement.as_ref().map(Hebergement::json),
            "fixee": self.fixee(),
        })
    }
}

type R<T> = Result<T, String>;

fn present(o: &Map<String, Value>, nom: &str) -> bool {
    champ(o, nom).is_some()
}

fn entier_opt(o: &Map<String, Value>, nom: &str, bornes: (i64, i64)) -> R<Option<i64>> {
    match champ(o, nom) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => match n.as_i64() {
            Some(v) if (bornes.0..=bornes.1).contains(&v) => Ok(Some(v)),
            _ => Err(format!("{nom} : de {} à {}", bornes.0, bornes.1)),
        },
        Some(_) => Err(format!("{nom} : entier attendu")),
    }
}

fn texte_borne(o: &Map<String, Value>, nom: &str, max: usize) -> R<Option<String>> {
    match champ(o, nom) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(String::new())),
        Some(Value::String(s)) => {
            let s = s.trim();
            if s.chars().count() > max || s.chars().any(char::is_control) {
                Err(format!("{nom} : {max} caractères au plus"))
            } else {
                Ok(Some(s.to_string()))
            }
        }
        Some(_) => Err(format!("{nom} : texte attendu")),
    }
}

fn booleen(o: &Map<String, Value>, nom: &str, defaut: bool) -> R<bool> {
    match champ(o, nom) {
        None | Some(Value::Null) => Ok(defaut),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(format!("{nom} : booléen attendu")),
    }
}

fn reel(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite())
}

pub fn point_de(o: &Map<String, Value>, nom: &str) -> R<Option<Option<Point>>> {
    let (lat, lon) = (champ(o, "lat"), champ(o, "lon"));
    match (lat, lon) {
        (None, None) => Ok(None),
        (None | Some(Value::Null), None | Some(Value::Null)) => Ok(Some(None)),
        _ => {
            let (Some(lat), Some(lon)) = (reel(lat), reel(lon)) else {
                return Err(format!("{nom} : lat et lon numériques attendus"));
            };
            let p = Point::new(lat, lon);
            if !en_france(p) {
                return Err(format!("{nom} : hors de France"));
            }
            Ok(Some(Some(p)))
        }
    }
}

fn objet<'a>(o: &'a Map<String, Value>, nom: &str) -> R<Option<&'a Map<String, Value>>> {
    match champ(o, nom) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Object(m)) => Ok(Some(m)),
        Some(_) => Err(format!("{nom} : objet attendu")),
    }
}

fn heure_opt(o: &Map<String, Value>, nom: &str) -> R<Option<Option<i16>>> {
    match champ(o, nom) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(s)) => lire_hhmm(s)
            .map(|m| Some(Some(m as i16)))
            .ok_or_else(|| format!("{nom} : HH:MM attendu")),
        Some(_) => Err(format!("{nom} : HH:MM attendu")),
    }
}

pub fn lire_nuit(m: &Map<String, Value>, base: &ReglesNuit) -> R<ReglesNuit> {
    let mut n = base.clone();
    if let Some(h) = heure_opt(m, "heure_limite")? {
        n.heure_limite_min = h;
    }
    if present(m, "conduite_max_min") {
        n.conduite_max_min = entier_opt(m, "conduite_max_min", (30, 900))?.map(|v| v as i16);
    }
    if present(m, "distance_max_km") {
        n.distance_max_km = entier_opt(m, "distance_max_km", (10, 2000))?.map(|v| v as i16);
    }
    if present(m, "point") {
        n.point = match objet(m, "point")? {
            None => None,
            Some(p) => point_de(p, "nuit.point")?.flatten(),
        };
    }
    if present(m, "rayon_km") {
        n.rayon_km = entier_opt(m, "rayon_km", (1, 50))?.unwrap_or(15) as i16;
    }
    if let Some(r) = heure_opt(m, "reprise")? {
        n.reprise_min = r.unwrap_or(480);
    }
    Ok(n)
}

pub fn lire_hotel(m: &Map<String, Value>, base: &Hotel) -> R<Hotel> {
    let mut h = base.clone();
    if present(m, "prix_nuit_cents") {
        h.prix_nuit_cents = entier_opt(m, "prix_nuit_cents", (0, 10_000_000))?.map(|v| v as i32);
    }
    if present(m, "nuits") {
        h.nuits = entier_opt(m, "nuits", (1, 30))?.unwrap_or(1) as i16;
    }
    if let Some(l) = texte_borne(m, "lien", 500)? {
        if !l.is_empty() && !l.starts_with("https://") {
            return Err("hotel.lien : adresse https:// attendue".into());
        }
        h.lien = l;
    }
    Ok(h)
}

pub fn lire_options(m: &Map<String, Value>, base: &OptionsJour) -> R<OptionsJour> {
    Ok(OptionsJour {
        eviter_peages: booleen(m, "eviter_peages", base.eviter_peages)?,
        eviter_autoroutes: booleen(m, "eviter_autoroutes", base.eviter_autoroutes)?,
        eviter_ferries: booleen(m, "eviter_ferries", base.eviter_ferries)?,
    })
}

pub fn peage_manuel(o: &Map<String, Value>) -> R<Option<i32>> {
    Ok(entier_opt(o, "peage_manuel_cents", (0, 10_000_000))?.map(|v| v as i32))
}

pub fn lire_etape(v: &Value, ancienne: Option<&Etape>) -> R<Etape> {
    let Value::Object(o) = v else {
        return Err("étape : objet attendu".into());
    };
    let type_ = champ(o, "type")
        .and_then(Value::as_str)
        .and_then(TypeEtape::depuis)
        .ok_or("type : depart, arret, passage, nuit ou destination")?;
    let base = ancienne.cloned().unwrap_or_else(|| Etape::nouvelle(type_));
    let mut e = Etape {
        type_,
        id: ancienne.and_then(|a| a.id.clone()),
        ..base
    };
    if let Some(nom) = texte_borne(o, "nom", 120)? {
        e.nom = nom;
    }
    match point_de(o, "étape")? {
        Some(p) => e.point = p,
        None if ancienne.is_none() => e.point = None,
        None => {}
    }
    e.depart_at = None;
    e.duree_min = None;
    match type_ {
        TypeEtape::Depart => {
            let texte = champ(o, "depart_at")
                .and_then(Value::as_str)
                .ok_or("depart_at requis pour le départ")?;
            let t = DateTime::parse_from_rfc3339(texte)
                .map_err(|_| "depart_at : date RFC 3339 attendue")?;
            e.depart_at = Some(t.with_timezone(&Utc));
        }
        TypeEtape::Arret => {
            e.duree_min = Some(
                entier_opt(o, "duree_min", (1, 1440))?
                    .ok_or("duree_min requise pour un arrêt (1 à 1440)")? as i16,
            );
        }
        _ => {}
    }
    if let Some(n) = objet(o, "nuit")? {
        e.nuit = lire_nuit(n, &e.nuit)?;
    }
    if let Some(h) = objet(o, "hotel")? {
        e.hotel = lire_hotel(h, &e.hotel)?;
    }
    if let Some(op) = objet(o, "options")? {
        e.options = lire_options(op, &e.options)?;
    }
    if present(o, "peage_manuel_cents") {
        e.peage_manuel_cents = peage_manuel(o)?;
    }
    if type_ != TypeEtape::Nuit {
        e.nuit = ReglesNuit::default();
        e.hotel = Hotel::default();
    }
    if !matches!(type_, TypeEtape::Depart | TypeEtape::Nuit) {
        e.options = OptionsJour::default();
        e.peage_manuel_cents = None;
    }
    if !e.fixee()
        || e.hebergement
            .as_ref()
            .is_some_and(|_| ancienne.is_none_or(|a| a.point != e.point))
    {
        e.hebergement = None;
    }
    Ok(e)
}

pub fn valider_brouillon(etapes: &[Etape]) -> R<()> {
    if etapes.len() > ETAPES_MAX {
        return Err(format!("{ETAPES_MAX} étapes au plus"));
    }
    let dernier = etapes.len().saturating_sub(1);
    let mut nuits = 0;
    for (i, e) in etapes.iter().enumerate() {
        match e.type_ {
            TypeEtape::Depart if i != 0 => {
                return Err("un seul départ, en première position".into());
            }
            TypeEtape::Destination if i != dernier => {
                return Err("une seule destination, en dernière position".into());
            }
            TypeEtape::Nuit => {
                nuits += 1;
                if etapes
                    .get(i + 1)
                    .is_some_and(|s| s.type_ == TypeEtape::Nuit)
                {
                    return Err("jamais deux nuits de suite".into());
                }
                if e.point.is_none() && !e.nuit.a_une_regle() {
                    return Err("une nuit sans lieu demande au moins une règle".into());
                }
            }
            _ if e.point.is_none() => return Err(format!("étape {} : lat et lon requis", i + 1)),
            _ => {}
        }
    }
    if nuits > NUITS_MAX {
        return Err(format!("{NUITS_MAX} nuits au plus"));
    }
    Ok(())
}

pub fn valider(etapes: &[Etape]) -> R<()> {
    valider_brouillon(etapes)?;
    if etapes.len() < 2 {
        return Err(format!("de 2 à {ETAPES_MAX} étapes"));
    }
    if etapes[0].type_ != TypeEtape::Depart {
        return Err("la première étape est le départ".into());
    }
    if etapes[etapes.len() - 1].type_ != TypeEtape::Destination {
        return Err("la dernière étape est la destination".into());
    }
    Ok(())
}

const COLONNES_ETAPE: &str = "id::text, type, nom, lat, lon, depart_txt, duree_min, nuit_heure_limite_min, nuit_conduite_max_min,
    nuit_distance_max_km, nuit_point_lat, nuit_point_lon, nuit_rayon_km, reprise_min, hebergement_id, hebergement_nom,
    hebergement_site, hotel_prix_nuit_cents, hotel_nuits, hotel_lien, eviter_peages, eviter_autoroutes, eviter_ferries,
    peage_manuel_cents";

fn point_opt(lat: Option<f64>, lon: Option<f64>) -> Option<Point> {
    Some(Point::new(lat?, lon?))
}

fn etape_de(r: &PgRow) -> Result<Etape, sqlx::Error> {
    let type_: String = r.try_get(1)?;
    let depart: Option<String> = r.try_get(5)?;
    let heb: Option<String> = r.try_get(14)?;
    Ok(Etape {
        id: Some(r.try_get(0)?),
        type_: TypeEtape::depuis(&type_).unwrap_or(TypeEtape::Passage),
        nom: r.try_get(2)?,
        point: point_opt(r.try_get(3)?, r.try_get(4)?),
        depart_at: depart
            .and_then(|d| DateTime::parse_from_rfc3339(&servers::rfc3339(&d)).ok())
            .map(|d| d.with_timezone(&Utc)),
        duree_min: r.try_get(6)?,
        nuit: ReglesNuit {
            heure_limite_min: r.try_get(7)?,
            conduite_max_min: r.try_get(8)?,
            distance_max_km: r.try_get(9)?,
            point: point_opt(r.try_get(10)?, r.try_get(11)?),
            rayon_km: r.try_get(12)?,
            reprise_min: r.try_get(13)?,
        },
        hebergement: match heb {
            Some(id) => Some(Hebergement {
                id,
                nom: r.try_get::<Option<String>, _>(15)?.unwrap_or_default(),
                site_web: r.try_get::<Option<String>, _>(16)?.unwrap_or_default(),
            }),
            None => None,
        },
        hotel: Hotel {
            prix_nuit_cents: r.try_get(17)?,
            nuits: r.try_get(18)?,
            lien: r.try_get(19)?,
        },
        options: OptionsJour {
            eviter_peages: r.try_get(20)?,
            eviter_autoroutes: r.try_get(21)?,
            eviter_ferries: r.try_get(22)?,
        },
        peage_manuel_cents: r.try_get(23)?,
    })
}

pub async fn charger_etapes<'e, E>(ex: E, voyage: &str) -> Result<Vec<Etape>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    let lignes = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {COLONNES_ETAPE} FROM (SELECT *, {} AS depart_txt FROM voyage_etapes WHERE voyage_id=$1::uuid) e ORDER BY position",
        servers::horodatage("depart_at")
    )))
    .bind(voyage)
    .fetch_all(ex)
    .await?;
    lignes.iter().map(etape_de).collect()
}

pub async fn ecrire_etapes(
    tx: &mut Transaction<'_, Postgres>,
    voyage: &str,
    etapes: &[Etape],
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM voyage_etapes WHERE voyage_id=$1::uuid")
        .bind(voyage)
        .execute(&mut **tx)
        .await?;
    for (i, e) in etapes.iter().enumerate() {
        let n = &e.nuit;
        sqlx::query(
            "INSERT INTO voyage_etapes (id, voyage_id, position, type, nom, lat, lon, depart_at, duree_min,
                nuit_heure_limite_min, nuit_conduite_max_min, nuit_distance_max_km, nuit_point_lat, nuit_point_lon,
                nuit_rayon_km, reprise_min, hebergement_id, hebergement_nom, hebergement_site, hotel_prix_nuit_cents,
                hotel_nuits, hotel_lien, eviter_peages, eviter_autoroutes, eviter_ferries, peage_manuel_cents)
             VALUES (coalesce($1::uuid, gen_random_uuid()), $2::uuid, $3, $4, $5, $6, $7, $8::text::timestamptz, $9,
                $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22, $23, $24, $25, $26)",
        )
        .bind(&e.id)
        .bind(voyage)
        .bind(i as i16)
        .bind(e.type_.code())
        .bind(&e.nom)
        .bind(e.point.map(|p| p.lat))
        .bind(e.point.map(|p| p.lon))
        .bind(e.depart_at.map(rfc3339))
        .bind(e.duree_min)
        .bind(n.heure_limite_min)
        .bind(n.conduite_max_min)
        .bind(n.distance_max_km)
        .bind(n.point.map(|p| p.lat))
        .bind(n.point.map(|p| p.lon))
        .bind(n.rayon_km)
        .bind(n.reprise_min)
        .bind(e.hebergement.as_ref().map(|h| h.id.clone()))
        .bind(e.hebergement.as_ref().map(|h| h.nom.clone()))
        .bind(e.hebergement.as_ref().map(|h| h.site_web.clone()))
        .bind(e.hotel.prix_nuit_cents)
        .bind(e.hotel.nuits)
        .bind(&e.hotel.lien)
        .bind(e.options.eviter_peages)
        .bind(e.options.eviter_autoroutes)
        .bind(e.options.eviter_ferries)
        .bind(e.peage_manuel_cents)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Vehicule {
    pub id: String,
    pub nom: String,
    pub carburant: String,
    pub conso_l_100: f64,
    pub autonomie_km: i32,
    pub classe_peage: i16,
}

impl Vehicule {
    pub fn json(&self) -> Value {
        json!({
            "id": self.id, "nom": self.nom, "carburant": self.carburant, "conso_l_100": self.conso_l_100,
            "autonomie_km": self.autonomie_km, "classe_peage": self.classe_peage,
        })
    }
}

pub fn lire_carburant(o: &Map<String, Value>) -> R<&str> {
    Ok(champ(o, "carburant")
        .and_then(Value::as_str)
        .filter(|c| CARBURANTS.contains(c))
        .ok_or("carburant : gazole, sp95, sp98, e10, e85 ou gplc")?)
}

pub fn lire_conso(o: &Map<String, Value>) -> R<f64> {
    Ok(reel(champ(o, "conso_l_100"))
        .filter(|c| *c > 0.0 && *c <= 40.0)
        .ok_or("conso_l_100 : de 0 à 40")?)
}

pub fn lire_vehicule(o: &Map<String, Value>) -> R<Vehicule> {
    let nom = texte_borne(o, "nom", 60)?.unwrap_or_default();
    if nom.is_empty() {
        return Err("nom : 1 à 60 caractères".into());
    }
    let carburant = lire_carburant(o)?.to_string();
    let conso_l_100 = lire_conso(o)?;
    let autonomie_km =
        entier_opt(o, "autonomie_km", (50, 3000))?.ok_or("autonomie_km : de 50 à 3000")? as i32;
    let classe_peage = entier_opt(o, "classe_peage", (1, 5))?.unwrap_or(1) as i16;
    Ok(Vehicule {
        id: String::new(),
        nom,
        carburant,
        conso_l_100,
        autonomie_km,
        classe_peage,
    })
}

pub const COLONNES_VEHICULE: &str =
    "id::text, nom, carburant, conso_l_100, autonomie_km, classe_peage";

pub fn vehicule_de(r: &PgRow) -> Result<Vehicule, sqlx::Error> {
    Ok(Vehicule {
        id: r.try_get(0)?,
        nom: r.try_get(1)?,
        carburant: r.try_get(2)?,
        conso_l_100: r.try_get(3)?,
        autonomie_km: r.try_get(4)?,
        classe_peage: r.try_get(5)?,
    })
}

pub async fn vehicule(
    pool: &PgPool,
    id: &str,
    user: &str,
) -> Result<Option<Vehicule>, sqlx::Error> {
    if !servers::uuid_valide(id) {
        return Ok(None);
    }
    let r = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {COLONNES_VEHICULE} FROM voyage_vehicules WHERE id=$1::uuid AND user_sub=$2"
    )))
    .bind(id)
    .bind(user)
    .fetch_optional(pool)
    .await?;
    r.as_ref().map(vehicule_de).transpose()
}

#[derive(Clone, Debug)]
pub struct Voyage {
    pub id: String,
    pub user_sub: String,
    pub titre: String,
    pub vehicule_id: Option<String>,
    pub pauses_actives: bool,
    pub pause_toutes_min: i16,
    pub pause_duree_min: i16,
    pub prix_litre_manuel_mil: Option<i32>,
    pub calcul: Option<Value>,
    pub perime: bool,
    pub created_at: String,
    pub updated_at: String,
}

pub async fn voyage(pool: &PgPool, id: &str) -> Result<Option<Voyage>, sqlx::Error> {
    if !servers::uuid_valide(id) {
        return Ok(None);
    }
    let r = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT id::text, user_sub, titre, vehicule_id::text, pauses_actives, pause_toutes_min, pause_duree_min,
            prix_litre_manuel_mil, calcul, coalesce(updated_at > calcule_at, false), {}, {}
         FROM voyages WHERE id=$1::uuid",
        servers::horodatage("created_at"),
        servers::horodatage("updated_at"),
    )))
    .bind(id)
    .fetch_optional(pool)
    .await?;
    let Some(r) = r else { return Ok(None) };
    Ok(Some(Voyage {
        id: r.try_get(0)?,
        user_sub: r.try_get(1)?,
        titre: r.try_get(2)?,
        vehicule_id: r.try_get(3)?,
        pauses_actives: r.try_get(4)?,
        pause_toutes_min: r.try_get(5)?,
        pause_duree_min: r.try_get(6)?,
        prix_litre_manuel_mil: r.try_get(7)?,
        calcul: r.try_get(8)?,
        perime: r.try_get(9)?,
        created_at: servers::rfc3339(&r.try_get::<String, _>(10)?),
        updated_at: servers::rfc3339(&r.try_get::<String, _>(11)?),
    }))
}

pub async fn voyage_json(pool: &PgPool, v: &Voyage) -> Result<Map<String, Value>, sqlx::Error> {
    let etapes = charger_etapes(pool, &v.id).await?;
    let vehicule = match &v.vehicule_id {
        Some(id) => vehicule(pool, id, &v.user_sub).await?,
        None => None,
    };
    let mut m = Map::new();
    m.insert("id".into(), json!(v.id));
    m.insert("titre".into(), json!(v.titre));
    m.insert("vehicule_id".into(), json!(v.vehicule_id));
    m.insert(
        "vehicule".into(),
        vehicule.as_ref().map_or(Value::Null, Vehicule::json),
    );
    m.insert(
        "pauses".into(),
        json!({"actives": v.pauses_actives, "toutes_min": v.pause_toutes_min, "duree_min": v.pause_duree_min}),
    );
    m.insert(
        "prix_litre_manuel_mil".into(),
        json!(v.prix_litre_manuel_mil),
    );
    m.insert(
        "etapes".into(),
        Value::Array(etapes.iter().enumerate().map(|(i, e)| e.json(i)).collect()),
    );
    m.insert("calcul".into(), v.calcul.clone().unwrap_or(Value::Null));
    m.insert("calcul_perime".into(), json!(v.perime));
    m.insert("created_at".into(), json!(v.created_at));
    m.insert("updated_at".into(), json!(v.updated_at));
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(v: Value) -> R<Etape> {
        lire_etape(&v, None)
    }

    fn base() -> Vec<Etape> {
        vec![
            e(json!({"type": "depart", "lat": 47.3, "lon": 5.0, "depart_at": "2027-07-14T06:30:00Z"})).unwrap(),
            e(json!({"type": "nuit", "nuit": {"heure_limite": "19:00"}})).unwrap(),
            e(json!({"type": "destination", "lat": 43.3, "lon": 5.4})).unwrap(),
        ]
    }

    #[test]
    fn lecture_des_etapes() {
        let d = &base()[0];
        assert_eq!(rfc3339(d.depart_at.unwrap()), "2027-07-14T06:30:00Z");
        let n = e(json!({"type": "nuit", "nuit": {"heure_limite": "19:00", "rayon_km": 20, "reprise": "07:30"},
                         "hotel": {"prix_nuit_cents": 8900, "nuits": 2, "lien": "https://h.fr"}})).unwrap();
        assert_eq!(
            (n.nuit.heure_limite_min, n.nuit.rayon_km, n.nuit.reprise_min),
            (Some(1140), 20, 450)
        );
        assert_eq!((n.hotel.prix_nuit_cents, n.hotel.nuits), (Some(8900), 2));
        assert!(!n.fixee());
        let j = n.json(1);
        assert_eq!(j["nuit"]["heure_limite"], "19:00");
        assert_eq!(j["nuit"]["reprise"], "07:30");
        assert_eq!(j["fixee"], false);
        let a = e(json!({"type": "arret", "lat": 46.0, "lon": 4.0, "duree_min": 30, "nuit": {"heure_limite": "19:00"}})).unwrap();
        assert_eq!((a.duree_min, a.nuit.heure_limite_min), (Some(30), None));
        for mauvaise in [
            json!({"type": "voler"}),
            json!({"type": "depart", "lat": 47.0, "lon": 5.0}),
            json!({"type": "arret", "lat": 47.0, "lon": 5.0}),
            json!({"type": "arret", "lat": 47.0, "lon": 5.0, "duree_min": 0}),
            json!({"type": "passage", "lat": 40.4, "lon": -3.7}),
            json!({"type": "passage", "lat": 47.0}),
            json!({"type": "nuit", "hotel": {"lien": "http://h.fr"}}),
            json!({"type": "nuit", "nuit": {"heure_limite": "25:00"}}),
            json!({"type": "nuit", "nuit": {"conduite_max_min": 10}}),
            json!({"type": "passage", "lat": 47.0, "lon": 5.0, "nom": "x".repeat(121)}),
            json!([]),
        ] {
            assert!(e(mauvaise.clone()).is_err(), "{mauvaise}");
        }
    }

    #[test]
    fn validation_de_la_liste() {
        let b = base();
        assert!(valider(&b).is_ok());
        assert!(valider_brouillon(&[]).is_ok());
        assert!(valider(&[]).is_err());
        assert!(valider(&b[..1]).is_err());
        assert!(valider_brouillon(&b[..1]).is_ok());
        assert!(valider_brouillon(&[b[0].clone(), b[1].clone()]).is_ok());
        assert!(valider_brouillon(&b[2..]).is_ok());
        assert!(valider(&[b[0].clone(), b[1].clone()]).is_err());
        assert!(valider_brouillon(&[b[2].clone(), b[0].clone()]).is_err());
        let mut sans_regle = b.clone();
        sans_regle[1].nuit = ReglesNuit::default();
        assert!(valider(&sans_regle).is_err());
        let mut deux_nuits = b.clone();
        deux_nuits.insert(1, b[1].clone());
        assert!(valider(&deux_nuits).is_err());
        let mut inverse = b.clone();
        inverse.swap(0, 2);
        assert!(valider(&inverse).is_err());
        assert!(valider_brouillon(&inverse).is_err());
        let mut sans_lieu = b.clone();
        sans_lieu[2].point = None;
        assert!(valider(&sans_lieu).is_err());
        assert!(valider_brouillon(&sans_lieu).is_err());
    }

    #[test]
    fn vehicules() {
        let ok =
            json!({"nom": "Clio", "carburant": "gazole", "conso_l_100": 5.2, "autonomie_km": 900});
        let v = lire_vehicule(ok.as_object().unwrap()).unwrap();
        assert_eq!((v.classe_peage, v.autonomie_km), (1, 900));
        for mauvais in [
            json!({"nom": "", "carburant": "gazole", "conso_l_100": 5.2, "autonomie_km": 900}),
            json!({"nom": "C", "carburant": "kerosene", "conso_l_100": 5.2, "autonomie_km": 900}),
            json!({"nom": "C", "carburant": "gazole", "conso_l_100": 0, "autonomie_km": 900}),
            json!({"nom": "C", "carburant": "gazole", "conso_l_100": 5, "autonomie_km": 20}),
            json!({"nom": "C", "carburant": "gazole", "conso_l_100": 5, "autonomie_km": 900, "classe_peage": 6}),
        ] {
            assert!(
                lire_vehicule(mauvais.as_object().unwrap()).is_err(),
                "{mauvais}"
            );
        }
    }
}
