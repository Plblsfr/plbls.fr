use axum::{
    body::Bytes,
    extract::{Path, State},
    response::Response,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::{
    etat::AppState,
    http::{bd, corps, cree, introuvable, invalide, ok, sans_contenu},
    statut::etat,
};

const COLONNES: &str = "id, nom AS name, groupe AS \"group\", genre AS kind, cible AS target,
    statut_attendu AS expected_status, texte_attendu AS expected_text, intervalle AS interval_s,
    delai AS timeout_s, publique AS public, active, en_ligne, depuis AS since, latence AS latency_ms,
    erreur AS error, verifiee_le AS checked_at";

#[derive(FromRow, Serialize)]
struct Surveillance {
    id: i64,
    name: String,
    group: String,
    kind: String,
    target: String,
    expected_status: Option<i32>,
    expected_text: Option<String>,
    interval_s: i32,
    timeout_s: i32,
    public: bool,
    active: bool,
    #[serde(skip)]
    en_ligne: Option<bool>,
    #[sqlx(skip)]
    state: &'static str,
    since: Option<DateTime<Utc>>,
    latency_ms: Option<i32>,
    error: Option<String>,
    checked_at: Option<DateTime<Utc>>,
}

impl Surveillance {
    fn avec_etat(mut self) -> Self {
        self.state = etat(self.active, self.en_ligne);
        self
    }
}

#[derive(Deserialize)]
pub struct Saisie {
    name: String,
    #[serde(default)]
    group: String,
    kind: String,
    target: String,
    #[serde(default)]
    expected_status: Option<i32>,
    #[serde(default)]
    expected_text: Option<String>,
    interval_s: i32,
    timeout_s: i32,
    public: bool,
    active: bool,
}

fn cible_tcp(cible: &str) -> bool {
    cible.rsplit_once(':').is_some_and(|(hote, port)| {
        !hote.is_empty()
            && !hote.contains(|c: char| c.is_whitespace() || c == '/')
            && port.parse::<u16>().is_ok_and(|p| p > 0)
    })
}

impl Saisie {
    fn lire(octets: &[u8]) -> Result<Self, Response> {
        let mut s: Self = corps(
            octets,
            "corps attendu : {name, group?, kind, target, expected_status?, expected_text?, interval_s, timeout_s, public, active}",
        )?;
        s.name = s.name.trim().to_string();
        s.group = s.group.trim().to_string();
        s.target = s.target.trim().to_string();
        s.expected_text = s.expected_text.filter(|t| !t.is_empty());
        if !(1..=80).contains(&s.name.chars().count()) {
            return Err(invalide("nom attendu : 1 à 80 caractères"));
        }
        if s.group.chars().count() > 80 {
            return Err(invalide("groupe trop long : 80 caractères au plus"));
        }
        if s.target.len() > 2000 {
            return Err(invalide("cible trop longue"));
        }
        match s.kind.as_str() {
            "http" => {
                if !reqwest::Url::parse(&s.target)
                    .is_ok_and(|u| commun::http::url_publique(&u, true))
                {
                    return Err(invalide(
                        "adresse attendue : http:// ou https://, sans identifiants",
                    ));
                }
            }
            "tcp" => {
                if !cible_tcp(&s.target) {
                    return Err(invalide("cible attendue : hôte:port"));
                }
                s.expected_status = None;
                s.expected_text = None;
            }
            _ => return Err(invalide("type attendu : http ou tcp")),
        }
        if s.expected_status.is_some_and(|c| !(100..=599).contains(&c)) {
            return Err(invalide("code HTTP attendu : 100 à 599"));
        }
        if s.expected_text
            .as_ref()
            .is_some_and(|t| t.chars().count() > 200)
        {
            return Err(invalide("texte attendu trop long : 200 caractères au plus"));
        }
        if !(30..=3600).contains(&s.interval_s) {
            return Err(invalide("intervalle attendu : 30 à 3600 secondes"));
        }
        if !(1..=30).contains(&s.timeout_s) {
            return Err(invalide("délai attendu : 1 à 30 secondes"));
        }
        Ok(s)
    }
}

pub async fn lister(State(state): State<AppState>) -> Response {
    let sql = format!("SELECT {COLONNES} FROM surveillances ORDER BY groupe, nom, id");
    match sqlx::query_as::<_, Surveillance>(sqlx::AssertSqlSafe(sql))
        .fetch_all(state.pool())
        .await
    {
        Ok(l) => ok(&l
            .into_iter()
            .map(Surveillance::avec_etat)
            .collect::<Vec<_>>()),
        Err(e) => bd(e),
    }
}

pub async fn creer(State(state): State<AppState>, octets: Bytes) -> Response {
    let s = match Saisie::lire(&octets) {
        Ok(s) => s,
        Err(r) => return r,
    };
    let sql = format!(
        "INSERT INTO surveillances
             (nom, groupe, genre, cible, statut_attendu, texte_attendu, intervalle, delai, publique, active)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) RETURNING {COLONNES}"
    );
    let r = sqlx::query_as::<_, Surveillance>(sqlx::AssertSqlSafe(sql))
        .bind(&s.name)
        .bind(&s.group)
        .bind(&s.kind)
        .bind(&s.target)
        .bind(s.expected_status)
        .bind(&s.expected_text)
        .bind(s.interval_s)
        .bind(s.timeout_s)
        .bind(s.public)
        .bind(s.active)
        .fetch_one(state.pool())
        .await;
    *state.statut().lock().await = None;
    match r {
        Ok(s) => cree(&s.avec_etat()),
        Err(e) => bd(e),
    }
}

pub async fn modifier(
    State(state): State<AppState>,
    Path(id): Path<String>,
    octets: Bytes,
) -> Response {
    let r = modifier_(&state, &id, &octets).await;
    *state.statut().lock().await = None;
    match r {
        Ok(r) | Err(r) => r,
    }
}

async fn modifier_(state: &AppState, id: &str, octets: &[u8]) -> Result<Response, Response> {
    let id: i64 = id.parse().map_err(|_| introuvable())?;
    let s = Saisie::lire(octets)?;
    let mut tx = state.pool().begin().await.map_err(bd)?;
    let avant: (String, String, bool) =
        sqlx::query_as("SELECT genre, cible, active FROM surveillances WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(bd)?
            .ok_or_else(introuvable)?;
    let repartir = avant != (s.kind.clone(), s.target.clone(), s.active);
    if repartir {
        sqlx::query("UPDATE incidents SET fin = now() WHERE surveillance_id = $1 AND fin IS NULL")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(bd)?;
        sqlx::query(
            "UPDATE surveillances SET en_ligne = NULL, depuis = NULL, echecs = 0, premier_echec = NULL,
                 latence = NULL, erreur = NULL WHERE id = $1",
        )
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(bd)?;
    }
    let sql = format!(
        "UPDATE surveillances SET nom = $2, groupe = $3, genre = $4, cible = $5, statut_attendu = $6,
             texte_attendu = $7, intervalle = $8, delai = $9, publique = $10, active = $11,
             prochaine_le = now()
         WHERE id = $1 RETURNING {COLONNES}"
    );
    let m = sqlx::query_as::<_, Surveillance>(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .bind(&s.name)
        .bind(&s.group)
        .bind(&s.kind)
        .bind(&s.target)
        .bind(s.expected_status)
        .bind(&s.expected_text)
        .bind(s.interval_s)
        .bind(s.timeout_s)
        .bind(s.public)
        .bind(s.active)
        .fetch_one(&mut *tx)
        .await
        .map_err(bd)?;
    tx.commit().await.map_err(bd)?;
    Ok(ok(&m.avec_etat()))
}

pub async fn supprimer(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    let Ok(id) = id.parse::<i64>() else {
        return introuvable();
    };
    let r = sqlx::query("DELETE FROM surveillances WHERE id = $1")
        .bind(id)
        .execute(state.pool())
        .await;
    *state.statut().lock().await = None;
    match r {
        Ok(r) if r.rows_affected() == 0 => introuvable(),
        Ok(_) => sans_contenu(),
        Err(e) => bd(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn accepte(modif: serde_json::Value) -> bool {
        let mut v = json!({
            "name": "Site", "kind": "http", "target": "https://plbls.fr", "interval_s": 60,
            "timeout_s": 10, "public": true, "active": true,
        });
        v.as_object_mut()
            .unwrap()
            .extend(modif.as_object().unwrap().clone());
        Saisie::lire(v.to_string().as_bytes()).is_ok()
    }

    #[test]
    fn saisies() {
        for bonne in [
            json!({}),
            json!({"target": "http://aegis:8080/healthz", "expected_status": 401, "expected_text": "ok"}),
            json!({"kind": "tcp", "target": "voice.plbls.fr:7881"}),
            json!({"kind": "tcp", "target": "[::1]:22"}),
        ] {
            assert!(accepte(bonne.clone()), "{bonne}");
        }
        for mauvaise in [
            json!({"name": "  "}),
            json!({"name": "x".repeat(81)}),
            json!({"target": "plbls.fr"}),
            json!({"target": "ftp://plbls.fr"}),
            json!({"target": "https://moi:secret@plbls.fr"}),
            json!({"kind": "tcp", "target": "plbls.fr"}),
            json!({"kind": "tcp", "target": "plbls.fr:0"}),
            json!({"kind": "tcp", "target": ":80"}),
            json!({"kind": "tcp", "target": "https://plbls.fr:443"}),
            json!({"kind": "ping"}),
            json!({"expected_status": 99}),
            json!({"interval_s": 5}),
            json!({"timeout_s": 31}),
        ] {
            assert!(!accepte(mauvaise.clone()), "{mauvaise}");
        }
    }
}
