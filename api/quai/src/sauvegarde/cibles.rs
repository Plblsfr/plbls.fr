use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use sqlx::{Row, SqlitePool, sqlite::SqliteRow};

use super::{Retention, planification::Planification};
use crate::{
    coffre::modele::{cle_valide, portee_valide},
    http::Erreur,
};

pub const IMAGE_POSTGRES: &str = "postgres:17-alpine";
pub const HOTE_POSTGRES: &str = "postgres-main";
pub const RESEAU_POSTGRES: &str = "postgres-net";
pub const UTILISATEUR_POSTGRES: &str = "postgres";
pub const RETENTION_MAX: u32 = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GenreCible {
    #[serde(rename = "postgres")]
    Postgres,
    #[serde(rename = "volumes")]
    Volumes,
    #[serde(rename = "etat")]
    Etat,
}

impl GenreCible {
    pub fn texte(self) -> &'static str {
        match self {
            GenreCible::Postgres => "postgres",
            GenreCible::Volumes => "volumes",
            GenreCible::Etat => "etat",
        }
    }

    pub fn lire(v: &str) -> Option<Self> {
        [GenreCible::Postgres, GenreCible::Volumes, GenreCible::Etat]
            .into_iter()
            .find(|g| g.texte() == v)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceCoffre {
    #[serde(rename = "scope")]
    pub portee: String,
    #[serde(rename = "key")]
    pub cle: String,
}

fn hote_defaut() -> String {
    HOTE_POSTGRES.into()
}

fn port_defaut() -> u16 {
    5432
}

fn reseau_defaut() -> String {
    RESEAU_POSTGRES.into()
}

fn image_defaut() -> String {
    IMAGE_POSTGRES.into()
}

fn utilisateur_defaut() -> String {
    UTILISATEUR_POSTGRES.into()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParametresPostgres {
    #[serde(rename = "host", default = "hote_defaut")]
    pub hote: String,
    #[serde(default = "port_defaut")]
    pub port: u16,
    #[serde(rename = "network", default = "reseau_defaut")]
    pub reseau: String,
    #[serde(default = "image_defaut")]
    pub image: String,
    #[serde(rename = "user", default = "utilisateur_defaut")]
    pub utilisateur: String,
    #[serde(rename = "password")]
    pub mot_de_passe: ReferenceCoffre,
    #[serde(rename = "databases", default)]
    pub bases: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VolumeCible {
    #[serde(rename = "name")]
    pub nom: String,
    #[serde(default)]
    pub pause: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Cible {
    pub id: i64,
    #[serde(rename = "name")]
    pub nom: String,
    #[serde(rename = "kind")]
    pub genre: GenreCible,
    #[serde(rename = "enabled")]
    pub active: bool,
    #[serde(rename = "schedule")]
    pub planification: Option<String>,
    pub retention: Retention,
    pub postgres: Option<ParametresPostgres>,
    pub volumes: Vec<VolumeCible>,
    #[serde(rename = "created_at")]
    pub cree_le: String,
    #[serde(rename = "updated_at")]
    pub modifie_le: String,
}

impl Cible {
    pub fn planification(&self) -> Option<Planification> {
        self.planification
            .as_deref()
            .and_then(|p| Planification::lire(p).ok())
    }
}

fn vrai() -> bool {
    true
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Saisie {
    #[serde(rename = "name")]
    pub nom: Option<String>,
    #[serde(rename = "kind")]
    pub genre: Option<GenreCible>,
    #[serde(rename = "enabled", default = "vrai")]
    pub active: bool,
    #[serde(rename = "schedule", default)]
    pub planification: Option<String>,
    #[serde(default)]
    pub retention: Retention,
    pub postgres: Option<ParametresPostgres>,
    pub volumes: Option<Vec<VolumeCible>>,
}

pub fn nom_valide(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= 64
        && !n.starts_with('.')
        && n.bytes()
            .all(|o| o.is_ascii_alphanumeric() || matches!(o, b'-' | b'_' | b'.'))
}

pub fn base_valide(n: &str) -> bool {
    let mut o = n.bytes();
    n.len() <= 63
        && o.next()
            .is_some_and(|p| p.is_ascii_alphabetic() || p == b'_')
        && o.all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

pub fn volume_valide(n: &str) -> bool {
    let mut o = n.bytes();
    n.len() <= 128
        && o.next().is_some_and(|p| p.is_ascii_alphanumeric())
        && o.all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'-'))
}

fn hote_valide(h: &str) -> bool {
    !h.is_empty()
        && h.len() <= 253
        && !h.starts_with('-')
        && h.bytes()
            .all(|o| o.is_ascii_alphanumeric() || matches!(o, b'.' | b'-' | b'_'))
}

fn image_valide(i: &str) -> bool {
    !i.is_empty()
        && i.len() <= 256
        && !i.starts_with('-')
        && i.bytes().all(|o| {
            o.is_ascii_alphanumeric() || matches!(o, b'.' | b'-' | b'_' | b'/' | b':' | b'@')
        })
}

fn verifier_postgres(p: &ParametresPostgres) -> Result<(), String> {
    if !hote_valide(&p.hote) {
        return Err(format!("postgres.host invalide : {}", p.hote));
    }
    if p.port == 0 {
        return Err("postgres.port invalide".into());
    }
    if !volume_valide(&p.reseau) {
        return Err(format!("postgres.network invalide : {}", p.reseau));
    }
    if !image_valide(&p.image) {
        return Err(format!("postgres.image invalide : {}", p.image));
    }
    if !base_valide(&p.utilisateur) {
        return Err(format!("postgres.user invalide : {}", p.utilisateur));
    }
    if !portee_valide(&p.mot_de_passe.portee) || !cle_valide(&p.mot_de_passe.cle) {
        return Err("postgres.password : {scope, key} d'une entrée du coffre attendu".into());
    }
    let mut vues = HashSet::new();
    for b in &p.bases {
        if !base_valide(b) {
            return Err(format!("postgres.databases : nom de base invalide « {b} »"));
        }
        if !vues.insert(b) {
            return Err(format!("postgres.databases : {b} en double"));
        }
    }
    Ok(())
}

pub struct Valide {
    pub nom: String,
    pub genre: GenreCible,
    pub active: bool,
    pub planification: Option<String>,
    pub retention: Retention,
    pub postgres: Option<ParametresPostgres>,
    pub volumes: Vec<VolumeCible>,
}

impl Valide {
    fn parametres(&self) -> String {
        match self.genre {
            GenreCible::Postgres => serde_json::to_string(&self.postgres),
            GenreCible::Volumes => serde_json::to_string(&self.volumes),
            GenreCible::Etat => Ok("{}".into()),
        }
        .expect("paramètres JSON")
    }
}

pub fn valider(s: Saisie, existante: Option<&Cible>) -> Result<Valide, String> {
    let nom = match (s.nom, existante) {
        (Some(n), Some(c)) if n != c.nom => return Err("name ne change pas".into()),
        (_, Some(c)) => c.nom.clone(),
        (Some(n), None) => n,
        (None, None) => return Err("name requis".into()),
    };
    let genre = match (s.genre, existante) {
        (Some(g), Some(c)) if g != c.genre => return Err("kind ne change pas".into()),
        (_, Some(c)) => c.genre,
        (Some(g), None) => g,
        (None, None) => return Err("kind requis (postgres, volumes, etat)".into()),
    };
    if !nom_valide(&nom) {
        return Err(format!(
            "name invalide : {nom} (lettres, chiffres, - _ ., 64 caractères au plus)"
        ));
    }
    let planification = s
        .planification
        .filter(|p| !p.trim().is_empty())
        .map(|p| Planification::lire(&p).map(|p| p.texte().to_string()))
        .transpose()?;
    let r = &s.retention;
    if [r.horaire, r.quotidien, r.hebdomadaire, r.mensuel]
        .iter()
        .any(|n| *n > RETENTION_MAX)
    {
        return Err(format!("retention : {RETENTION_MAX} au plus par période"));
    }
    let (postgres, volumes) = match genre {
        GenreCible::Postgres => {
            if s.volumes.is_some() {
                return Err("volumes réservé au genre volumes".into());
            }
            let p = s.postgres.ok_or("postgres requis pour le genre postgres")?;
            verifier_postgres(&p)?;
            (Some(p), vec![])
        }
        GenreCible::Volumes => {
            if s.postgres.is_some() {
                return Err("postgres réservé au genre postgres".into());
            }
            let v = s.volumes.unwrap_or_default();
            if v.is_empty() {
                return Err("volumes : au moins un volume".into());
            }
            let mut vus = HashSet::new();
            for x in &v {
                if !volume_valide(&x.nom) {
                    return Err(format!("volumes : nom invalide « {} »", x.nom));
                }
                if !vus.insert(&x.nom) {
                    return Err(format!("volumes : {} en double", x.nom));
                }
            }
            (None, v)
        }
        GenreCible::Etat => {
            if s.postgres.is_some() || s.volumes.is_some() {
                return Err("le genre etat ne prend ni postgres ni volumes".into());
            }
            (None, vec![])
        }
    };
    Ok(Valide {
        nom,
        genre,
        active: s.active,
        planification,
        retention: s.retention,
        postgres,
        volumes,
    })
}

macro_rules! choisir {
    ($fin:literal) => {
        concat!("SELECT id, nom, genre, parametres, planification, retention, active, cree_le, modifie_le FROM sauvegarde_cibles ", $fin)
    };
}

fn illisible(quoi: &str) -> Erreur {
    tracing::error!("cible de sauvegarde : {quoi} illisible");
    Erreur::interne()
}

fn ligne(l: &SqliteRow) -> Result<Cible, Erreur> {
    let genre = GenreCible::lire(l.get("genre")).ok_or_else(|| illisible("genre"))?;
    let parametres: &str = l.get("parametres");
    let (postgres, volumes) = match genre {
        GenreCible::Postgres => (
            Some(serde_json::from_str(parametres).map_err(|_| illisible("paramètres"))?),
            vec![],
        ),
        GenreCible::Volumes => (
            None,
            serde_json::from_str(parametres).map_err(|_| illisible("paramètres"))?,
        ),
        GenreCible::Etat => (None, vec![]),
    };
    Ok(Cible {
        id: l.get("id"),
        nom: l.get("nom"),
        genre,
        active: l.get::<i64, _>("active") == 1,
        planification: l.get("planification"),
        retention: serde_json::from_str(l.get("retention")).map_err(|_| illisible("rétention"))?,
        postgres,
        volumes,
        cree_le: l.get("cree_le"),
        modifie_le: l.get("modifie_le"),
    })
}

pub async fn lister(base: &SqlitePool) -> Result<Vec<Cible>, Erreur> {
    sqlx::query(choisir!("ORDER BY nom"))
        .fetch_all(base)
        .await?
        .iter()
        .map(ligne)
        .collect()
}

pub async fn lire(base: &SqlitePool, id: i64) -> Result<Option<Cible>, Erreur> {
    sqlx::query(choisir!("WHERE id = ?"))
        .bind(id)
        .fetch_optional(base)
        .await?
        .as_ref()
        .map(ligne)
        .transpose()
}

pub async fn lire_par_nom(base: &SqlitePool, nom: &str) -> Result<Option<Cible>, Erreur> {
    sqlx::query(choisir!("WHERE nom = ?"))
        .bind(nom)
        .fetch_optional(base)
        .await?
        .as_ref()
        .map(ligne)
        .transpose()
}

pub fn introuvable(id: i64) -> Erreur {
    Erreur::introuvable(format!("cible de sauvegarde {id} inconnue"))
}

pub async fn exiger(base: &SqlitePool, id: i64) -> Result<Cible, Erreur> {
    lire(base, id).await?.ok_or_else(|| introuvable(id))
}

pub async fn creer(base: &SqlitePool, v: &Valide) -> Result<Cible, Erreur> {
    let maintenant = chrono::Utc::now().to_rfc3339();
    let r = sqlx::query_scalar::<_, i64>(
        "INSERT INTO sauvegarde_cibles (nom, genre, parametres, planification, retention, active, cree_le, modifie_le)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(&v.nom)
    .bind(v.genre.texte())
    .bind(v.parametres())
    .bind(&v.planification)
    .bind(serde_json::to_string(&v.retention).expect("rétention JSON"))
    .bind(i64::from(v.active))
    .bind(&maintenant)
    .bind(&maintenant)
    .fetch_one(base)
    .await;
    let id = match r {
        Ok(id) => id,
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
            return Err(Erreur::conflit(
                "backup_target_exists",
                format!("une cible s'appelle déjà {}", v.nom),
            ));
        }
        Err(e) => return Err(e.into()),
    };
    exiger(base, id).await
}

pub async fn remplacer(base: &SqlitePool, id: i64, v: &Valide) -> Result<Cible, Erreur> {
    sqlx::query(
        "UPDATE sauvegarde_cibles SET parametres = ?, planification = ?, retention = ?, active = ?, modifie_le = ? WHERE id = ?",
    )
    .bind(v.parametres())
    .bind(&v.planification)
    .bind(serde_json::to_string(&v.retention).expect("rétention JSON"))
    .bind(i64::from(v.active))
    .bind(chrono::Utc::now().to_rfc3339())
    .bind(id)
    .execute(base)
    .await?;
    exiger(base, id).await
}

pub async fn supprimer(base: &SqlitePool, id: i64) -> Result<(), Erreur> {
    let n = sqlx::query("DELETE FROM sauvegarde_cibles WHERE id = ?")
        .bind(id)
        .execute(base)
        .await?
        .rows_affected();
    if n == 0 {
        return Err(introuvable(id));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn saisie(v: serde_json::Value) -> Saisie {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn validation() {
        let v = valider(
            saisie(
                json!({"name": "pg", "kind": "postgres", "schedule": "0 3 * * *",
                "postgres": {"password": {"scope": "commun", "key": "POSTGRES_PASSWORD"}}}),
            ),
            None,
        )
        .unwrap();
        let p = v.postgres.unwrap();
        assert_eq!(
            (p.hote.as_str(), p.port, p.image.as_str()),
            (HOTE_POSTGRES, 5432, IMAGE_POSTGRES)
        );
        assert_eq!(v.planification.as_deref(), Some("0 3 * * *"));
        for (faux, attendu) in [
            (json!({"kind": "etat"}), "name requis"),
            (json!({"name": "x"}), "kind requis"),
            (json!({"name": "../x", "kind": "etat"}), "name invalide"),
            (
                json!({"name": "x", "kind": "etat", "schedule": "tous les jours"}),
                "cron",
            ),
            (
                json!({"name": "x", "kind": "etat", "volumes": []}),
                "ni postgres",
            ),
            (
                json!({"name": "x", "kind": "volumes", "volumes": []}),
                "au moins",
            ),
            (
                json!({"name": "x", "kind": "volumes", "volumes": [{"name": "-v"}]}),
                "nom invalide",
            ),
            (
                json!({"name": "x", "kind": "volumes", "volumes": [{"name": "a"}, {"name": "a"}]}),
                "double",
            ),
            (json!({"name": "x", "kind": "postgres"}), "postgres requis"),
            (
                json!({"name": "x", "kind": "postgres", "postgres": {"password": {"scope": "commun", "key": "P"}, "databases": ["--help"]}}),
                "nom de base",
            ),
            (
                json!({"name": "x", "kind": "postgres", "postgres": {"password": {"scope": "commun", "key": "P"}, "host": "-h"}}),
                "host",
            ),
            (
                json!({"name": "x", "kind": "etat", "retention": {"daily": 5000}}),
                "au plus",
            ),
        ] {
            let e = valider(saisie(faux.clone()), None)
                .err()
                .unwrap_or_default();
            assert!(e.contains(attendu), "{faux} : {e}");
        }
        assert!(
            serde_json::from_value::<Saisie>(json!({"name": "x", "kind": "etat", "inconnu": 1}))
                .is_err()
        );
    }
}
