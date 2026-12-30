use std::net::{IpAddr, Ipv6Addr};

use axum::{
    Json,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::Response,
};
use chrono::{DateTime, Utc};
use reqwest::Method;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::Row;

use crate::{
    etat::AppState,
    http::{bd, erreur, introuvable, invalide, ok, sans_contenu},
};

const RAISON_MAX: usize = 200;

fn reseau(ip: Ipv6Addr) -> Ipv6Addr {
    Ipv6Addr::from_bits(ip.to_bits() & (u128::MAX << 64))
}

fn publique(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let [a, b, ..] = v.octets();
            !(v.is_private()
                || v.is_loopback()
                || v.is_link_local()
                || a == 0
                || a >= 224
                || (a == 100 && (64..128).contains(&b)))
        }
        IpAddr::V6(v) => v.segments()[0] & 0xe000 == 0x2000,
    }
}

fn normale(texte: &str) -> Option<String> {
    let ip: IpAddr = texte.trim().trim_end_matches("/64").parse().ok()?;
    match ip.to_canonical() {
        IpAddr::V4(v) => Some(v.to_string()),
        IpAddr::V6(v) => Some(format!("{}/64", reseau(v))),
    }
}

fn bannissable(texte: &str) -> Result<String, &'static str> {
    let normale = normale(texte).ok_or("adresse IP invalide")?;
    let ip: IpAddr = normale
        .trim_end_matches("/64")
        .parse()
        .map_err(|_| "adresse IP invalide")?;
    if publique(ip) {
        Ok(normale)
    } else {
        Err(
            "cette adresse est privée (Tailscale ou réseau interne) : la bannir couperait tes propres appareils",
        )
    }
}

#[derive(Deserialize)]
pub struct Demande {
    ip: String,
    #[serde(default)]
    reason: String,
    #[serde(default)]
    force: bool,
}

pub async fn bannir(
    State(state): State<AppState>,
    entetes: HeaderMap,
    Json(d): Json<Demande>,
) -> Result<Response, Response> {
    let adresse = bannissable(&d.ip).map_err(invalide)?;
    if !d.force {
        let habituelles: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT ip FROM lignes WHERE ip IS NOT NULL AND cible IN ('connexion', 'vps') AND (
               details->>'genre' = 'ssh' OR details->>'genre' = 'LOGIN' AND compte IN (
                 SELECT a.compte FROM lignes a WHERE a.cible IN ('action', 'consultation') AND a.compte NOT LIKE 'service:%'))",
        )
        .fetch_all(state.pool())
        .await
        .map_err(bd)?;
        if habituelles
            .iter()
            .any(|ip| normale(ip).as_ref() == Some(&adresse))
        {
            return Err(erreur(
                StatusCode::CONFLICT,
                "admin_address",
                "un administrateur s'est déjà connecté depuis cette adresse",
            ));
        }
    }
    let par = commun::taniere::admin(&entetes, &state.config().jeton_taniere)
        .map(|a| a.sub)
        .unwrap_or_default();
    let raison: String = d
        .reason
        .chars()
        .filter(|c| !c.is_control())
        .take(RAISON_MAX)
        .collect();
    sqlx::query(
        "INSERT INTO bannis (adresse, raison, par) VALUES ($1, $2, $3)
         ON CONFLICT (adresse) DO UPDATE SET retire = false, raison = $2, par = $3, le = now(), echec = ''",
    )
    .bind(&adresse)
    .bind(raison.trim())
    .bind(par)
    .execute(state.pool())
    .await
    .map_err(bd)?;
    tracing::info!(target: commun::journal::ACTION, cible = adresse, "adresse bannie");
    synchroniser(&state).await.map_err(bd)?;
    lister(State(state)).await
}

#[derive(Deserialize)]
pub struct Visee {
    ip: String,
}

pub async fn debannir(
    State(state): State<AppState>,
    Query(q): Query<Visee>,
) -> Result<Response, Response> {
    let adresse = normale(&q.ip).ok_or_else(|| invalide("adresse IP invalide"))?;
    let n = sqlx::query("UPDATE bannis SET retire = true, echec = '' WHERE adresse = $1")
        .bind(&adresse)
        .execute(state.pool())
        .await
        .map_err(bd)?
        .rows_affected();
    if n == 0 {
        return Err(introuvable());
    }
    tracing::info!(target: commun::journal::ACTION, cible = adresse, "adresse débannie");
    synchroniser(&state).await.map_err(bd)?;
    Ok(sans_contenu())
}

pub async fn lister(State(state): State<AppState>) -> Result<Response, Response> {
    let lignes = sqlx::query(
        "SELECT adresse, raison, par, le, retire, regle, vps, echec FROM bannis ORDER BY le DESC",
    )
    .fetch_all(state.pool())
    .await
    .map_err(bd)?;
    let bannis: Vec<Value> = lignes
        .iter()
        .map(|l| {
            json!({
                "ip": l.get::<String, _>("adresse"),
                "reason": l.get::<String, _>("raison"),
                "by": l.get::<String, _>("par"),
                "at": l.get::<DateTime<Utc>, _>("le"),
                "removing": l.get::<bool, _>("retire"),
                "applied": l.get::<Option<String>, _>("regle").is_some(),
                "vps": l.get::<bool, _>("vps"),
                "error": l.get::<String, _>("echec"),
            })
        })
        .collect();
    Ok(ok(&json!({ "bans": bannis })))
}

#[derive(Deserialize)]
pub struct Etat {
    applied: Vec<String>,
}

pub async fn accorder(
    State(state): State<AppState>,
    Json(e): Json<Etat>,
) -> Result<Response, Response> {
    let posees: Vec<String> = e.applied.iter().filter_map(|a| normale(a)).collect();
    sqlx::query("UPDATE bannis SET vps = adresse = ANY($1) WHERE vps <> (adresse = ANY($1))")
        .bind(&posees)
        .execute(state.pool())
        .await
        .map_err(bd)?;
    let voulues: Vec<String> =
        sqlx::query_scalar("SELECT adresse FROM bannis WHERE NOT retire ORDER BY le")
            .fetch_all(state.pool())
            .await
            .map_err(bd)?;
    Ok(ok(&json!({ "bans": voulues })))
}

async fn cloudflare(
    state: &AppState,
    methode: Method,
    suite: &str,
    requete: &[(&str, &str)],
    corps: Option<Value>,
) -> Result<Value, String> {
    let cfg = state.config();
    if cfg.cloudflare_jeton.is_empty() || cfg.cloudflare_zone.is_empty() {
        return Err(
            "Cloudflare n'est pas réglé : CLOUDFLARE_BLOCAGE_TOKEN ou CLOUDFLARE_ZONE_ID est vide"
                .into(),
        );
    }
    let mut demande = state
        .http()
        .request(
            methode,
            format!(
                "{}/zones/{}/firewall/access_rules/rules{suite}",
                cfg.cloudflare_url, cfg.cloudflare_zone
            ),
        )
        .bearer_auth(&cfg.cloudflare_jeton)
        .query(requete);
    if let Some(c) = corps {
        demande = demande.json(&c);
    }
    let r = demande
        .send()
        .await
        .map_err(|e| format!("Cloudflare injoignable : {}", e.without_url()))?;
    let statut = r.status();
    if statut == StatusCode::NOT_FOUND && !suite.is_empty() {
        return Ok(Value::Null);
    }
    let v: Value = r.json().await.unwrap_or_default();
    if statut.is_success() && v["success"] == true {
        return Ok(v["result"].clone());
    }
    let detail = v["errors"][0]["message"].as_str().unwrap_or("sans détail");
    Err(format!(
        "Cloudflare refuse ({}) : {}",
        statut.as_u16(),
        detail.chars().take(RAISON_MAX).collect::<String>()
    ))
}

async fn poser(state: &AppState, adresse: &str) -> Result<String, String> {
    let genre = if adresse.contains('/') {
        "ip_range"
    } else {
        "ip"
    };
    let id = |v: &Value| v["id"].as_str().map(String::from);
    let deja = cloudflare(
        state,
        Method::GET,
        "",
        &[
            ("mode", "block"),
            ("configuration.target", genre),
            ("configuration.value", adresse),
        ],
        None,
    )
    .await?;
    let existante = deja
        .as_array()
        .into_iter()
        .flatten()
        .find(|r| r["mode"] == "block" && r["configuration"]["value"] == adresse);
    if let Some(regle) = existante.and_then(id) {
        return Ok(regle);
    }
    let corps = json!({"mode": "block", "configuration": {"target": genre, "value": adresse}, "notes": "Sentinelle"});
    let cree = cloudflare(state, Method::POST, "", &[], Some(corps)).await?;
    id(&cree).ok_or_else(|| "Cloudflare n'a pas donné l'identifiant de la règle".into())
}

pub async fn synchroniser(state: &AppState) -> Result<(), sqlx::Error> {
    let _tour = state.blocage().lock().await;
    let lignes: Vec<(String, bool, Option<String>)> =
        sqlx::query_as("SELECT adresse, retire, regle FROM bannis WHERE retire OR regle IS NULL")
            .fetch_all(state.pool())
            .await?;
    for (adresse, retire, regle) in lignes {
        let resultat = match (retire, &regle) {
            (false, _) => poser(state, &adresse).await.map(Some),
            (true, None) => Ok(None),
            (true, Some(id)) => cloudflare(state, Method::DELETE, &format!("/{id}"), &[], None)
                .await
                .map(|_| None),
        };
        let requete = match &resultat {
            Ok(Some(_)) => "UPDATE bannis SET regle = $2, echec = '' WHERE adresse = $1",
            Ok(None) => {
                "WITH garde AS (UPDATE bannis SET regle = NULL WHERE adresse = $1 AND NOT retire AND $2 = '')
                 DELETE FROM bannis WHERE adresse = $1 AND retire"
            }
            Err(e) => {
                tracing::warn!(adresse, "blocage non appliqué : {e}");
                "UPDATE bannis SET echec = $2 WHERE adresse = $1"
            }
        };
        let valeur = match resultat {
            Ok(id) => id.unwrap_or_default(),
            Err(e) => e,
        };
        sqlx::query(requete)
            .bind(&adresse)
            .bind(valeur)
            .execute(state.pool())
            .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seules_les_adresses_publiques_se_bannissent() {
        for (texte, attendu) in [
            ("203.0.113.7", "203.0.113.7"),
            (" ::ffff:203.0.113.7 ", "203.0.113.7"),
            ("2001:db8:1:2:3:4:5:6", "2001:db8:1:2::/64"),
            ("2001:db8:1:2::/64", "2001:db8:1:2::/64"),
        ] {
            assert_eq!(bannissable(texte).as_deref(), Ok(attendu));
        }
        for texte in [
            "",
            "exemple.fr",
            "203.0.113.0/24",
            "100.93.45.87",
            "10.0.0.1",
            "127.0.0.1",
            "172.18.0.4",
            "192.168.1.2",
            "0.0.0.0",
            "255.255.255.255",
            "::1",
            "fd7a:115c:a1e0::1",
            "fe80::1",
        ] {
            assert!(bannissable(texte).is_err(), "{texte}");
        }
    }
}
