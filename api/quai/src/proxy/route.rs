use std::{collections::BTreeMap, net::IpAddr};

use serde::{Deserialize, Serialize};
use sqlx::{Row, SqliteConnection, SqlitePool, sqlite::SqliteRow};

use crate::http::Erreur;

pub const CORPS_MAX_DEFAUT: u64 = 10 * 1024 * 1024;
pub const CORPS_MAX_PLAFOND: u64 = 1 << 30;
pub const DELAI_PLAFOND_S: u32 = 3600;

fn corps_max_defaut() -> u64 {
    CORPS_MAX_DEFAUT
}

fn connexion_defaut() -> u32 {
    5
}

fn lecture_defaut() -> u32 {
    60
}

fn vrai() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {
    #[serde(rename = "max_body_bytes", default = "corps_max_defaut")]
    pub corps_max: u64,
    #[serde(rename = "connect_timeout_s", default = "connexion_defaut")]
    pub delai_connexion_s: u32,
    #[serde(rename = "read_timeout_s", default = "lecture_defaut")]
    pub delai_lecture_s: u32,
    #[serde(default = "vrai")]
    pub websockets: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            corps_max: CORPS_MAX_DEFAUT,
            delai_connexion_s: connexion_defaut(),
            delai_lecture_s: lecture_defaut(),
            websockets: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    #[serde(rename = "domain")]
    pub domaine: String,
    #[serde(rename = "path_prefix", default)]
    pub prefixe: String,
    pub service: String,
    pub port: u16,
    #[serde(flatten)]
    pub options: Options,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Route {
    pub id: i64,
    #[serde(flatten)]
    pub definition: Definition,
    #[serde(rename = "created_at")]
    pub cree_le: String,
    #[serde(rename = "updated_at")]
    pub modifie_le: String,
}

pub fn domaine_valide(d: &str) -> bool {
    (3..=253).contains(&d.len())
        && d.contains('.')
        && d.split('.').all(|l| {
            (1..=63).contains(&l.len())
                && l.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
                && !l.starts_with('-')
                && !l.ends_with('-')
        })
}

pub fn prefixe_valide(p: &str) -> bool {
    p.is_empty()
        || (p.len() <= 200
            && p.starts_with('/')
            && !p.ends_with('/')
            && !p
                .split('/')
                .skip(1)
                .any(|s| s.is_empty() || s == "." || s == "..")
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_' | '.' | '~')))
}

pub fn prefixe_couvre(prefixe: &str, chemin: &str) -> bool {
    prefixe.is_empty()
        || chemin
            .strip_prefix(prefixe)
            .is_some_and(|reste| reste.is_empty() || reste.starts_with('/'))
}

impl Definition {
    pub fn normaliser(&mut self) {
        self.domaine = self
            .domaine
            .trim()
            .trim_end_matches('.')
            .to_ascii_lowercase();
        self.prefixe = self.prefixe.trim().to_string();
    }

    pub fn valider(&self) -> Result<(), String> {
        if !domaine_valide(&self.domaine) {
            return Err(format!(
                "domain : nom d'hôte complet attendu, sans joker ni port ({})",
                self.domaine
            ));
        }
        if !prefixe_valide(&self.prefixe) {
            return Err("path_prefix : vide, ou « /segment… » sans « / » final".into());
        }
        if self.port == 0 {
            return Err("port : 1 à 65535".into());
        }
        let o = &self.options;
        if !(1..=CORPS_MAX_PLAFOND).contains(&o.corps_max) {
            return Err(format!("max_body_bytes : 1 à {CORPS_MAX_PLAFOND}"));
        }
        for (nom, v) in [
            ("connect_timeout_s", o.delai_connexion_s),
            ("read_timeout_s", o.delai_lecture_s),
        ] {
            if !(1..=DELAI_PLAFOND_S).contains(&v) {
                return Err(format!("{nom} : 1 à {DELAI_PLAFOND_S} secondes"));
            }
        }
        Ok(())
    }
}

macro_rules! choisir {
    ($fin:literal) => {
        concat!("SELECT id, domaine, prefixe, service, port, corps_max, delai_connexion_s, delai_lecture_s, websockets, cree_le, modifie_le FROM routes ", $fin)
    };
}

fn ligne(l: &SqliteRow) -> Result<Route, Erreur> {
    let illisible = |col: &str| {
        tracing::error!("routes : colonne {col} illisible");
        Erreur::interne()
    };
    let port: i64 = l.get("port");
    let corps: i64 = l.get("corps_max");
    let connexion: i64 = l.get("delai_connexion_s");
    let lecture: i64 = l.get("delai_lecture_s");
    let ws: i64 = l.get("websockets");
    Ok(Route {
        id: l.get("id"),
        definition: Definition {
            domaine: l.get("domaine"),
            prefixe: l.get("prefixe"),
            service: l.get("service"),
            port: u16::try_from(port).map_err(|_| illisible("port"))?,
            options: Options {
                corps_max: u64::try_from(corps).map_err(|_| illisible("corps_max"))?,
                delai_connexion_s: u32::try_from(connexion)
                    .map_err(|_| illisible("delai_connexion_s"))?,
                delai_lecture_s: u32::try_from(lecture)
                    .map_err(|_| illisible("delai_lecture_s"))?,
                websockets: ws == 1,
            },
        },
        cree_le: l.get("cree_le"),
        modifie_le: l.get("modifie_le"),
    })
}

pub async fn lister(base: &SqlitePool) -> Result<Vec<Route>, Erreur> {
    sqlx::query(choisir!("ORDER BY domaine, prefixe"))
        .fetch_all(base)
        .await?
        .iter()
        .map(ligne)
        .collect()
}

pub async fn lire(base: &SqlitePool, id: i64) -> Result<Option<Route>, Erreur> {
    sqlx::query(choisir!("WHERE id = ?"))
        .bind(id)
        .fetch_optional(base)
        .await?
        .as_ref()
        .map(ligne)
        .transpose()
}

pub async fn exiger(base: &SqlitePool, id: i64) -> Result<Route, Erreur> {
    lire(base, id)
        .await?
        .ok_or_else(|| Erreur::introuvable(format!("route {id} inconnue")))
}

fn conflit(e: sqlx::Error, d: &Definition) -> Erreur {
    match &e {
        sqlx::Error::Database(b) if b.is_unique_violation() => Erreur::conflit(
            "route_conflict",
            format!(
                "une route existe déjà pour {}{}",
                d.domaine,
                if d.prefixe.is_empty() { "" } else { &d.prefixe }
            ),
        ),
        sqlx::Error::Database(b) if b.is_foreign_key_violation() => {
            Erreur::introuvable(format!("service {} inconnu", d.service))
        }
        _ => e.into(),
    }
}

async fn exiger_service(base: &SqlitePool, service: &str) -> Result<(), Erreur> {
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM services WHERE nom = ?")
        .bind(service)
        .fetch_one(base)
        .await?;
    if n == 0 {
        return Err(Erreur::introuvable(format!("service {service} inconnu")));
    }
    Ok(())
}

pub async fn creer_sur(c: &mut SqliteConnection, d: &Definition) -> Result<i64, Erreur> {
    let maintenant = chrono::Utc::now().to_rfc3339();
    sqlx::query_scalar(
        "INSERT INTO routes (domaine, prefixe, service, port, corps_max, delai_connexion_s, delai_lecture_s, websockets, cree_le, modifie_le)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(&d.domaine)
    .bind(&d.prefixe)
    .bind(&d.service)
    .bind(i64::from(d.port))
    .bind(i64::try_from(d.options.corps_max).unwrap_or(i64::MAX))
    .bind(i64::from(d.options.delai_connexion_s))
    .bind(i64::from(d.options.delai_lecture_s))
    .bind(i64::from(d.options.websockets))
    .bind(&maintenant)
    .bind(&maintenant)
    .fetch_one(&mut *c)
    .await
    .map_err(|e| conflit(e, d))
}

pub async fn creer(base: &SqlitePool, d: &Definition) -> Result<Route, Erreur> {
    exiger_service(base, &d.service).await?;
    let id = creer_sur(&mut *base.acquire().await?, d).await?;
    exiger(base, id).await
}

pub async fn remplacer(base: &SqlitePool, id: i64, d: &Definition) -> Result<Route, Erreur> {
    exiger(base, id).await?;
    exiger_service(base, &d.service).await?;
    sqlx::query(
        "UPDATE routes SET domaine = ?, prefixe = ?, service = ?, port = ?, corps_max = ?, delai_connexion_s = ?, delai_lecture_s = ?, websockets = ?, modifie_le = ? WHERE id = ?",
    )
    .bind(&d.domaine)
    .bind(&d.prefixe)
    .bind(&d.service)
    .bind(i64::from(d.port))
    .bind(i64::try_from(d.options.corps_max).unwrap_or(i64::MAX))
    .bind(i64::from(d.options.delai_connexion_s))
    .bind(i64::from(d.options.delai_lecture_s))
    .bind(i64::from(d.options.websockets))
    .bind(chrono::Utc::now().to_rfc3339())
    .bind(id)
    .execute(base)
    .await
    .map_err(|e| conflit(e, d))?;
    exiger(base, id).await
}

pub async fn supprimer(base: &SqlitePool, id: i64) -> Result<Route, Erreur> {
    let r = exiger(base, id).await?;
    sqlx::query("DELETE FROM routes WHERE id = ?")
        .bind(id)
        .execute(base)
        .await?;
    Ok(r)
}

pub async fn services_routes(base: &SqlitePool) -> Result<Vec<String>, Erreur> {
    Ok(
        sqlx::query_scalar("SELECT DISTINCT service FROM routes ORDER BY service")
            .fetch_all(base)
            .await?,
    )
}

pub async fn domaines(base: &SqlitePool) -> Result<Vec<String>, Erreur> {
    Ok(
        sqlx::query_scalar("SELECT DISTINCT domaine FROM routes ORDER BY domaine")
            .fetch_all(base)
            .await?,
    )
}

pub async fn cibles(base: &SqlitePool) -> Result<BTreeMap<String, IpAddr>, Erreur> {
    let lignes: Vec<(String, String)> = sqlx::query_as("SELECT service, adresse FROM cibles")
        .fetch_all(base)
        .await?;
    Ok(lignes
        .into_iter()
        .filter_map(|(s, a)| match a.parse() {
            Ok(ip) => Some((s, ip)),
            Err(_) => {
                tracing::warn!("cible de {s} illisible : {a}");
                None
            }
        })
        .collect())
}

pub async fn cible(base: &SqlitePool, service: &str) -> Result<Option<IpAddr>, Erreur> {
    let a: Option<String> = sqlx::query_scalar("SELECT adresse FROM cibles WHERE service = ?")
        .bind(service)
        .fetch_optional(base)
        .await?;
    Ok(a.and_then(|a| a.parse().ok()))
}

pub async fn ecrire_cible(base: &SqlitePool, service: &str, ip: IpAddr) -> Result<(), Erreur> {
    exiger_service(base, service).await?;
    sqlx::query(
        "INSERT INTO cibles (service, adresse, modifie_le) VALUES (?, ?, ?)
         ON CONFLICT (service) DO UPDATE SET adresse = excluded.adresse, modifie_le = excluded.modifie_le",
    )
    .bind(service)
    .bind(ip.to_string())
    .bind(chrono::Utc::now().to_rfc3339())
    .execute(base)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn domaines_et_prefixes() {
        for ok in ["estompe.plbls.fr", "a.b", "x-1.plbls.fr"] {
            assert!(domaine_valide(ok), "{ok}");
        }
        for ko in [
            "plbls",
            "*.plbls.fr",
            "Estompe.plbls.fr",
            "-a.plbls.fr",
            "a..fr",
            "a.fr:443",
            "a_b.fr",
        ] {
            assert!(!domaine_valide(ko), "{ko}");
        }
        for ok in ["", "/api", "/api/v1", "/a-b_c.d~"] {
            assert!(prefixe_valide(ok), "{ok}");
        }
        for ko in [
            "api", "/api/", "/", "/a//b", "/a/../b", "/a?b", "/a b", "/%2e",
        ] {
            assert!(!prefixe_valide(ko), "{ko}");
        }
        assert!(prefixe_couvre("", "/x"));
        assert!(prefixe_couvre("/api", "/api"));
        assert!(prefixe_couvre("/api", "/api/x"));
        assert!(!prefixe_couvre("/api", "/apix"));
        assert!(!prefixe_couvre("/api", "/"));
    }

    #[test]
    fn definition_par_defaut_et_refus() {
        let mut d: Definition = serde_json::from_value(serde_json::json!({
            "domain": " Estompe.Plbls.fr. ",
            "service": "web",
            "port": 8080,
        }))
        .unwrap();
        d.normaliser();
        assert_eq!(d.domaine, "estompe.plbls.fr");
        assert_eq!(d.options, Options::default());
        d.valider().unwrap();
        let inconnu = serde_json::from_value::<Definition>(serde_json::json!({
            "domain": "a.fr", "service": "web", "port": 1, "tls": true,
        }));
        assert!(inconnu.is_err());
        for (champ, v) in [
            ("max_body_bytes", 0u64),
            ("connect_timeout_s", 0),
            ("read_timeout_s", 4000),
        ] {
            let mut d2 = d.clone();
            match champ {
                "max_body_bytes" => d2.options.corps_max = v,
                "connect_timeout_s" => d2.options.delai_connexion_s = v as u32,
                _ => d2.options.delai_lecture_s = v as u32,
            }
            assert!(d2.valider().unwrap_err().contains(champ));
        }
    }
}
