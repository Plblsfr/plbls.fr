use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;
use sqlx::{AssertSqlSafe, Row, SqliteConnection, SqlitePool, sqlite::SqliteRow};
use zeroize::Zeroizing;

use super::{
    HISTORIQUE_JOURS, HISTORIQUE_MAX, date,
    envoi::Notification,
    evaluation::{Action, EnCours},
    modele::{
        Canal, DefinitionRegle, DefinitionSilence, GenreCanal, GenreRegle, Regle, Severite,
        Silence, portee,
    },
};
use crate::{coffre::chiffrement::Coffre, http::Erreur};

const DOMAINE: &[u8] = b"quai:alertes:canal";
const SILENCES_GARDES: i64 = 7 * 86_400;

fn texte_date(t: Option<i64>) -> Option<String> {
    t.map(|t| date(t).to_rfc3339())
}

fn erreur_lien(e: sqlx::Error) -> Erreur {
    match &e {
        sqlx::Error::Database(d) if d.is_foreign_key_violation() => {
            Erreur::invalide("service ou canal inconnu")
        }
        sqlx::Error::Database(d) if d.is_unique_violation() => {
            Erreur::conflit("channel_exists", "un canal porte déjà ce nom")
        }
        _ => e.into(),
    }
}

async fn canaux_de(c: &mut SqliteConnection, regle: i64) -> Result<Vec<i64>, Erreur> {
    Ok(
        sqlx::query_scalar(
            "SELECT canal FROM alertes_regles_canaux WHERE regle = ? ORDER BY canal",
        )
        .bind(regle)
        .fetch_all(c)
        .await?,
    )
}

fn regle(r: &SqliteRow, canaux: Vec<i64>) -> Regle {
    Regle {
        id: r.get("id"),
        definition: DefinitionRegle {
            name: r.get("nom"),
            kind: GenreRegle::lire(r.get::<&str, _>("genre")).unwrap_or(GenreRegle::Sauvegarde),
            enabled: r.get::<i64, _>("active") == 1,
            severity: Severite::lire(r.get::<&str, _>("severite"))
                .unwrap_or(Severite::Avertissement),
            threshold: r.get("seuil"),
            for_s: r.get("delai"),
            service: r.get("service"),
            notify_resolved: r.get::<i64, _>("retour") == 1,
            channels: canaux,
        },
        cree_le: r.get("cree_le"),
        modifie_le: r.get("modifie_le"),
    }
}

const COLONNES_REGLE: &str =
    "id, nom, genre, active, severite, seuil, delai, service, retour, cree_le, modifie_le";

pub async fn regles(base: &SqlitePool) -> Result<Vec<Regle>, Erreur> {
    let mut c = base.acquire().await?;
    let lignes = sqlx::query(AssertSqlSafe(format!(
        "SELECT {COLONNES_REGLE} FROM alertes_regles ORDER BY id"
    )))
    .fetch_all(&mut *c)
    .await?;
    let liens: Vec<(i64, i64)> =
        sqlx::query_as("SELECT regle, canal FROM alertes_regles_canaux ORDER BY canal")
            .fetch_all(&mut *c)
            .await?;
    Ok(lignes
        .iter()
        .map(|l| {
            let id: i64 = l.get("id");
            regle(
                l,
                liens
                    .iter()
                    .filter(|(r, _)| *r == id)
                    .map(|(_, c)| *c)
                    .collect(),
            )
        })
        .collect())
}

pub async fn exiger_regle(base: &SqlitePool, id: i64) -> Result<Regle, Erreur> {
    let mut c = base.acquire().await?;
    let l = sqlx::query(AssertSqlSafe(format!(
        "SELECT {COLONNES_REGLE} FROM alertes_regles WHERE id = ?"
    )))
    .bind(id)
    .fetch_optional(&mut *c)
    .await?
    .ok_or_else(|| Erreur::introuvable(format!("règle {id} inconnue")))?;
    let canaux = canaux_de(&mut c, id).await?;
    Ok(regle(&l, canaux))
}

async fn lier(c: &mut SqliteConnection, id: i64, canaux: &[i64]) -> Result<(), Erreur> {
    sqlx::query("DELETE FROM alertes_regles_canaux WHERE regle = ?")
        .bind(id)
        .execute(&mut *c)
        .await?;
    for canal in canaux {
        sqlx::query("INSERT INTO alertes_regles_canaux (regle, canal) VALUES (?, ?)")
            .bind(id)
            .bind(canal)
            .execute(&mut *c)
            .await
            .map_err(erreur_lien)?;
    }
    Ok(())
}

pub async fn ecrire_regle(
    base: &SqlitePool,
    id: Option<i64>,
    d: &DefinitionRegle,
) -> Result<Regle, Erreur> {
    let maintenant = chrono::Utc::now().to_rfc3339();
    let mut t = base.begin().await?;
    let id = match id {
        Some(id) => {
            let n = sqlx::query(
                "UPDATE alertes_regles SET nom = ?, genre = ?, active = ?, severite = ?, seuil = ?, delai = ?, service = ?, retour = ?, modifie_le = ? WHERE id = ?",
            )
            .bind(&d.name)
            .bind(d.kind.cle())
            .bind(i64::from(d.enabled))
            .bind(d.severity.cle())
            .bind(d.threshold)
            .bind(d.for_s)
            .bind(&d.service)
            .bind(i64::from(d.notify_resolved))
            .bind(&maintenant)
            .bind(id)
            .execute(&mut *t)
            .await
            .map_err(erreur_lien)?
            .rows_affected();
            if n == 0 {
                return Err(Erreur::introuvable(format!("règle {id} inconnue")));
            }
            id
        }
        None => sqlx::query_scalar(
            "INSERT INTO alertes_regles (nom, genre, active, severite, seuil, delai, service, retour, cree_le, modifie_le)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
        )
        .bind(&d.name)
        .bind(d.kind.cle())
        .bind(i64::from(d.enabled))
        .bind(d.severity.cle())
        .bind(d.threshold)
        .bind(d.for_s)
        .bind(&d.service)
        .bind(i64::from(d.notify_resolved))
        .bind(&maintenant)
        .bind(&maintenant)
        .fetch_one(&mut *t)
        .await
        .map_err(erreur_lien)?,
    };
    lier(&mut t, id, &d.channels).await?;
    t.commit().await?;
    exiger_regle(base, id).await
}

pub async fn supprimer_regle(base: &SqlitePool, id: i64) -> Result<Regle, Erreur> {
    let r = exiger_regle(base, id).await?;
    sqlx::query("DELETE FROM alertes_regles WHERE id = ?")
        .bind(id)
        .execute(base)
        .await?;
    Ok(r)
}

const COLONNES_CANAL: &str = "id, nom, genre, active, config, cible, (secrets IS NOT NULL) AS a_secrets, secrets_poses, dernier_envoi, derniere_erreur, cree_le, modifie_le";

fn canal(r: &SqliteRow) -> Canal {
    Canal {
        id: r.get("id"),
        nom: r.get("nom"),
        genre: GenreCanal::lire(r.get::<&str, _>("genre")).unwrap_or(GenreCanal::Webhook),
        actif: r.get::<i64, _>("active") == 1,
        config: serde_json::from_str(r.get::<&str, _>("config")).unwrap_or_default(),
        secrets_poses: r
            .get::<&str, _>("secrets_poses")
            .split(',')
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect(),
        cible: r.get("cible"),
        dernier_envoi: texte_date(r.get("dernier_envoi")),
        derniere_erreur: r.get("derniere_erreur"),
        cree_le: r.get("cree_le"),
        modifie_le: r.get("modifie_le"),
    }
}

pub async fn canaux(base: &SqlitePool) -> Result<Vec<Canal>, Erreur> {
    let r = sqlx::query(AssertSqlSafe(format!(
        "SELECT {COLONNES_CANAL} FROM alertes_canaux ORDER BY nom"
    )))
    .fetch_all(base)
    .await?;
    Ok(r.iter().map(canal).collect())
}

pub async fn exiger_canal(base: &SqlitePool, id: i64) -> Result<Canal, Erreur> {
    let r = sqlx::query(AssertSqlSafe(format!(
        "SELECT {COLONNES_CANAL} FROM alertes_canaux WHERE id = ?"
    )))
    .bind(id)
    .fetch_optional(base)
    .await?;
    r.as_ref()
        .map(canal)
        .ok_or_else(|| Erreur::introuvable(format!("canal {id} inconnu")))
}

pub fn sceller(c: &Coffre, s: &BTreeMap<String, String>) -> Vec<u8> {
    let clair = Zeroizing::new(serde_json::to_vec(s).unwrap_or_default());
    c.sceller(&[DOMAINE], DOMAINE, &clair)
}

pub fn ouvrir(c: &Coffre, scelle: &[u8]) -> Result<BTreeMap<String, String>, Erreur> {
    let clair = c.ouvrir(&[DOMAINE], DOMAINE, scelle).map_err(|_| {
        tracing::error!("alertes : secrets d'un canal illisibles");
        Erreur::interne()
    })?;
    serde_json::from_slice(&clair).map_err(|_| Erreur::interne())
}

pub async fn secrets(
    base: &SqlitePool,
    coffre: Option<&Coffre>,
    id: i64,
) -> Result<BTreeMap<String, String>, Erreur> {
    let scelle: Option<Vec<u8>> =
        sqlx::query_scalar("SELECT secrets FROM alertes_canaux WHERE id = ?")
            .bind(id)
            .fetch_optional(base)
            .await?
            .flatten();
    match (scelle, coffre) {
        (None, _) => Ok(BTreeMap::new()),
        (Some(s), Some(c)) => ouvrir(c, &s),
        (Some(_), None) => Err(crate::coffre::injection::indisponible()),
    }
}

pub struct EcritureCanal<'a> {
    pub nom: &'a str,
    pub genre: GenreCanal,
    pub actif: bool,
    pub config: &'a Value,
    pub cible: &'a str,
    pub secrets: Option<Vec<u8>>,
    pub poses: String,
}

pub async fn ecrire_canal(
    base: &SqlitePool,
    id: Option<i64>,
    e: EcritureCanal<'_>,
) -> Result<Canal, Erreur> {
    let maintenant = chrono::Utc::now().to_rfc3339();
    let config = e.config.to_string();
    let id = match id {
        Some(id) => {
            let n = sqlx::query(
                "UPDATE alertes_canaux SET nom = ?, genre = ?, active = ?, config = ?, cible = ?, secrets = ?, secrets_poses = ?, modifie_le = ? WHERE id = ?",
            )
            .bind(e.nom)
            .bind(e.genre.cle())
            .bind(i64::from(e.actif))
            .bind(&config)
            .bind(e.cible)
            .bind(&e.secrets)
            .bind(&e.poses)
            .bind(&maintenant)
            .bind(id)
            .execute(base)
            .await
            .map_err(erreur_lien)?
            .rows_affected();
            if n == 0 {
                return Err(Erreur::introuvable(format!("canal {id} inconnu")));
            }
            id
        }
        None => sqlx::query_scalar(
            "INSERT INTO alertes_canaux (nom, genre, active, config, cible, secrets, secrets_poses, cree_le, modifie_le)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
        )
        .bind(e.nom)
        .bind(e.genre.cle())
        .bind(i64::from(e.actif))
        .bind(&config)
        .bind(e.cible)
        .bind(&e.secrets)
        .bind(&e.poses)
        .bind(&maintenant)
        .bind(&maintenant)
        .fetch_one(base)
        .await
        .map_err(erreur_lien)?,
    };
    exiger_canal(base, id).await
}

pub async fn supprimer_canal(base: &SqlitePool, id: i64) -> Result<Canal, Erreur> {
    let c = exiger_canal(base, id).await?;
    sqlx::query("DELETE FROM alertes_canaux WHERE id = ?")
        .bind(id)
        .execute(base)
        .await?;
    Ok(c)
}

pub async fn noter_envoi(base: &SqlitePool, id: i64, maintenant: i64, r: &Result<(), String>) {
    let q = match r {
        Ok(()) => sqlx::query(
            "UPDATE alertes_canaux SET dernier_envoi = ?, derniere_erreur = NULL WHERE id = ?",
        )
        .bind(maintenant)
        .bind(id),
        Err(m) => sqlx::query("UPDATE alertes_canaux SET derniere_erreur = ? WHERE id = ?")
            .bind(format!("{} : {m}", date(maintenant).to_rfc3339()))
            .bind(id),
    };
    if let Err(e) = q.execute(base).await {
        tracing::warn!("alertes : envoi du canal {id} non noté ({e})");
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Vue {
    pub id: i64,
    pub rule_id: Option<i64>,
    pub rule_name: String,
    pub kind: GenreRegle,
    pub severity: Severite,
    pub subject: String,
    pub service: Option<String>,
    pub message: String,
    pub value: Option<f64>,
    pub threshold: Option<f64>,
    pub status: String,
    pub started_at: String,
    pub resolved_at: Option<String>,
    pub last_seen_at: String,
    pub occurrences: i64,
    pub silenced: bool,
    pub acknowledged_at: Option<String>,
    pub acknowledged_by: Option<String>,
}

const COLONNES_ALERTE: &str = "id, regle, regle_nom, genre, severite, sujet, service, message, valeur, seuil, etat, debut, fin, dernier_le, occurrences, silencieuse, accuse_le, accuse_par";

fn vue(r: &SqliteRow) -> Vue {
    Vue {
        id: r.get("id"),
        rule_id: r.get("regle"),
        rule_name: r.get("regle_nom"),
        kind: GenreRegle::lire(r.get::<&str, _>("genre")).unwrap_or(GenreRegle::Sauvegarde),
        severity: Severite::lire(r.get::<&str, _>("severite")).unwrap_or(Severite::Avertissement),
        subject: r.get("sujet"),
        service: r.get("service"),
        message: r.get("message"),
        value: r.get("valeur"),
        threshold: r.get("seuil"),
        status: r.get("etat"),
        started_at: date(r.get("debut")).to_rfc3339(),
        resolved_at: texte_date(r.get("fin")),
        last_seen_at: date(r.get("dernier_le")).to_rfc3339(),
        occurrences: r.get("occurrences"),
        silenced: r.get::<i64, _>("silencieuse") == 1,
        acknowledged_at: texte_date(r.get("accuse_le")),
        acknowledged_by: r.get("accuse_par"),
    }
}

pub async fn en_cours(base: &SqlitePool) -> Result<Vec<EnCours>, Erreur> {
    let r = sqlx::query(
        "SELECT id, regle, sujet, service, silencieuse, dernier_le FROM alertes WHERE etat = 'firing' ORDER BY id",
    )
    .fetch_all(base)
    .await?;
    Ok(r.iter()
        .map(|l| EnCours {
            id: l.get("id"),
            regle: l.get("regle"),
            sujet: l.get("sujet"),
            service: l.get("service"),
            silencieuse: l.get::<i64, _>("silencieuse") == 1,
            dernier_le: l.get("dernier_le"),
        })
        .collect())
}

pub async fn lire(base: &SqlitePool, id: i64) -> Result<Vue, Erreur> {
    let r = sqlx::query(AssertSqlSafe(format!(
        "SELECT {COLONNES_ALERTE} FROM alertes WHERE id = ?"
    )))
    .bind(id)
    .fetch_optional(base)
    .await?;
    r.as_ref()
        .map(vue)
        .ok_or_else(|| Erreur::introuvable(format!("alerte {id} inconnue")))
}

pub async fn lister(
    base: &SqlitePool,
    etat: Option<&str>,
    limite: i64,
) -> Result<Vec<Vue>, Erreur> {
    let r = sqlx::query(AssertSqlSafe(format!(
        "SELECT {COLONNES_ALERTE} FROM alertes WHERE (?1 IS NULL OR etat = ?1) ORDER BY id DESC LIMIT ?2"
    )))
    .bind(etat)
    .bind(limite)
    .fetch_all(base)
    .await?;
    Ok(r.iter().map(vue).collect())
}

pub async fn compter_en_cours(base: &SqlitePool) -> Result<i64, Erreur> {
    Ok(
        sqlx::query_scalar("SELECT COUNT(*) FROM alertes WHERE etat = 'firing'")
            .fetch_one(base)
            .await?,
    )
}

pub async fn accuser(
    base: &SqlitePool,
    id: i64,
    qui: &str,
    maintenant: i64,
) -> Result<Vue, Erreur> {
    let a = lire(base, id).await?;
    if a.status != "firing" {
        return Err(Erreur::conflit(
            "alert_resolved",
            format!("alerte {id} déjà résolue"),
        ));
    }
    let ponctuelle = a.kind.ponctuel();
    sqlx::query(
        "UPDATE alertes SET accuse_le = ?, accuse_par = ?,
         etat = CASE WHEN ? THEN 'resolved' ELSE etat END, fin = CASE WHEN ? THEN ? ELSE fin END WHERE id = ?",
    )
    .bind(maintenant)
    .bind(qui)
    .bind(ponctuelle)
    .bind(ponctuelle)
    .bind(maintenant)
    .bind(id)
    .execute(base)
    .await?;
    lire(base, id).await
}

pub async fn appliquer(
    base: &SqlitePool,
    regles: &[Regle],
    actions: Vec<Action>,
    maintenant: i64,
) -> Result<Vec<Notification>, Erreur> {
    let mut notifications = vec![];
    for a in actions {
        let (id, notifier) = match a {
            Action::Ouvrir {
                regle,
                constat,
                occurrences,
                silencieuse,
            } => {
                let Some(r) = regles.iter().find(|r| r.id == regle) else {
                    continue;
                };
                let d = &r.definition;
                let id: i64 = sqlx::query_scalar(
                    "INSERT INTO alertes (regle, regle_nom, genre, severite, sujet, service, message, valeur, seuil, etat, debut, dernier_le, occurrences, silencieuse)
                     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 'firing', ?, ?, ?, ?) RETURNING id",
                )
                .bind(r.id)
                .bind(&d.name)
                .bind(d.kind.cle())
                .bind(d.severity.cle())
                .bind(&constat.sujet)
                .bind(&constat.service)
                .bind(&constat.message)
                .bind(constat.valeur)
                .bind(d.threshold)
                .bind(maintenant)
                .bind(maintenant)
                .bind(occurrences)
                .bind(i64::from(silencieuse))
                .fetch_one(base)
                .await?;
                (id, !silencieuse)
            }
            Action::Repeter {
                id,
                constat,
                occurrences,
            } => {
                sqlx::query(
                    "UPDATE alertes SET message = ?, valeur = ?, dernier_le = ?, occurrences = occurrences + ? WHERE id = ?",
                )
                .bind(&constat.message)
                .bind(constat.valeur)
                .bind(maintenant)
                .bind(occurrences)
                .bind(id)
                .execute(base)
                .await?;
                (id, false)
            }
            Action::Resoudre { id, notifier } => {
                sqlx::query("UPDATE alertes SET etat = 'resolved', fin = ? WHERE id = ? AND etat = 'firing'")
                    .bind(maintenant)
                    .bind(id)
                    .execute(base)
                    .await?;
                (id, notifier)
            }
        };
        if !notifier {
            continue;
        }
        let v = lire(base, id).await?;
        let canaux = v
            .rule_id
            .and_then(|r| regles.iter().find(|x| x.id == r))
            .map(|r| r.definition.channels.clone())
            .unwrap_or_default();
        if !canaux.is_empty() {
            notifications.push(Notification { alerte: v, canaux });
        }
    }
    Ok(notifications)
}

pub async fn purger(base: &SqlitePool, maintenant: i64) -> Result<(), Erreur> {
    sqlx::query("DELETE FROM alertes WHERE etat = 'resolved' AND fin < ?")
        .bind(maintenant - HISTORIQUE_JOURS * 86_400)
        .execute(base)
        .await?;
    sqlx::query(
        "DELETE FROM alertes WHERE etat = 'resolved' AND id NOT IN (SELECT id FROM alertes WHERE etat = 'resolved' ORDER BY id DESC LIMIT ?)",
    )
    .bind(HISTORIQUE_MAX)
    .execute(base)
    .await?;
    sqlx::query("DELETE FROM alertes_silences WHERE fin < ?")
        .bind(maintenant - SILENCES_GARDES)
        .execute(base)
        .await?;
    Ok(())
}

fn silence(r: &SqliteRow, maintenant: i64) -> Silence {
    let regle: Option<i64> = r.get("regle");
    let service: Option<String> = r.get("service");
    let fin: i64 = r.get("fin");
    Silence {
        id: r.get("id"),
        scope: portee(regle, service.as_deref()),
        rule_id: regle,
        service,
        jusqu_a: date(fin).to_rfc3339(),
        fin,
        reason: r.get("motif"),
        created_by: r.get("cree_par"),
        created_at: date(r.get("cree_le")).to_rfc3339(),
        active: fin > maintenant,
    }
}

pub async fn silences(base: &SqlitePool, maintenant: i64) -> Result<Vec<Silence>, Erreur> {
    let r = sqlx::query(
        "SELECT id, regle, service, fin, motif, cree_par, cree_le FROM alertes_silences ORDER BY fin DESC",
    )
    .fetch_all(base)
    .await?;
    Ok(r.iter().map(|l| silence(l, maintenant)).collect())
}

pub async fn silences_actifs(base: &SqlitePool, maintenant: i64) -> Result<Vec<Silence>, Erreur> {
    Ok(silences(base, maintenant)
        .await?
        .into_iter()
        .filter(|s| s.active)
        .collect())
}

pub async fn creer_silence(
    base: &SqlitePool,
    d: &DefinitionSilence,
    qui: &str,
    maintenant: i64,
) -> Result<Silence, Erreur> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO alertes_silences (regle, service, fin, motif, cree_par, cree_le) VALUES (?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(d.rule_id)
    .bind(&d.service)
    .bind(maintenant + d.duration_s)
    .bind(&d.reason)
    .bind(qui)
    .bind(maintenant)
    .fetch_one(base)
    .await
    .map_err(erreur_lien)?;
    silences(base, maintenant)
        .await?
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(Erreur::interne)
}

pub async fn supprimer_silence(base: &SqlitePool, id: i64) -> Result<(), Erreur> {
    let n = sqlx::query("DELETE FROM alertes_silences WHERE id = ?")
        .bind(id)
        .execute(base)
        .await?
        .rows_affected();
    if n == 0 {
        return Err(Erreur::introuvable(format!("silence {id} inconnu")));
    }
    Ok(())
}
