use std::collections::{BTreeMap, HashMap};

use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::StatusCode,
};
use chrono::Utc;
use serde_json::{Value, json};

use super::{
    depot,
    envoi::{self, Envoi},
    modele::{self, DefinitionCanal, DefinitionRegle, DefinitionSilence, GenreCanal},
};
use crate::{
    etat::AppState,
    garde::Personne,
    http::{Erreur, Reponse, cree, lire_json, ok, sans_contenu},
    journal,
};

const LIMITE_DEFAUT: i64 = 100;
const LIMITE_MAX: i64 = 500;

pub async fn lister(
    State(state): State<AppState>,
    Query(q): Query<HashMap<String, String>>,
) -> Reponse {
    let etat = match q.get("status").map(String::as_str) {
        None | Some("all") => None,
        Some(e @ ("firing" | "resolved")) => Some(e),
        Some(_) => return Err(Erreur::invalide("status : firing, resolved ou all")),
    };
    let limite = match q.get("limit") {
        None => LIMITE_DEFAUT,
        Some(v) => v
            .parse::<i64>()
            .ok()
            .filter(|n| *n > 0)
            .ok_or_else(|| Erreur::invalide("limit : entier positif attendu"))?
            .min(LIMITE_MAX),
    };
    let base = state.base();
    let attente: Vec<Value> = state
        .alertes()
        .en_attente()
        .into_iter()
        .map(|(r, s, d)| json!({"rule_id": r, "subject": s, "since": super::date(d).to_rfc3339()}))
        .collect();
    Ok(ok(&json!({
        "alerts": depot::lister(base, etat, limite).await?,
        "firing": depot::compter_en_cours(base).await?,
        "pending": attente,
        "silenced": !depot::silences_actifs(base, Utc::now().timestamp()).await?.is_empty(),
    })))
}

pub async fn accuser(State(state): State<AppState>, p: Personne, Path(id): Path<i64>) -> Reponse {
    let r = depot::accuser(state.base(), id, &p.identite.nom, Utc::now().timestamp()).await;
    journal::noter(
        state.base(),
        &p,
        "alert.ack",
        &format!("alert:{id}"),
        json!({}),
        &r,
    )
    .await;
    Ok(ok(&r?))
}

pub async fn lister_regles(State(state): State<AppState>) -> Reponse {
    Ok(ok(&json!({ "rules": depot::regles(state.base()).await? })))
}

fn regle_lue(corps: &[u8]) -> Result<DefinitionRegle, Erreur> {
    let mut d: DefinitionRegle = lire_json(corps)?;
    d.valider().map_err(Erreur::invalide)?;
    Ok(d)
}

fn details_regle(r: &Result<modele::Regle, Erreur>, corps: &[u8]) -> Value {
    match r {
        Ok(r) => json!(r.definition),
        Err(_) => {
            let v: Value = serde_json::from_slice(corps).unwrap_or_default();
            json!({ "kind": v["kind"].as_str().map(|k| k.chars().take(40).collect::<String>()) })
        }
    }
}

pub async fn creer_regle(State(state): State<AppState>, p: Personne, corps: Bytes) -> Reponse {
    let r = async { depot::ecrire_regle(state.base(), None, &regle_lue(&corps)?).await }.await;
    let cible = match &r {
        Ok(r) => format!("alert-rule:{}", r.id),
        Err(_) => "alert-rule:new".into(),
    };
    journal::noter(
        state.base(),
        &p,
        "alert.rule.create",
        &cible,
        details_regle(&r, &corps),
        &r,
    )
    .await;
    Ok(cree(&r?))
}

pub async fn modifier_regle(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<i64>,
    corps: Bytes,
) -> Reponse {
    let r = async { depot::ecrire_regle(state.base(), Some(id), &regle_lue(&corps)?).await }.await;
    journal::noter(
        state.base(),
        &p,
        "alert.rule.update",
        &format!("alert-rule:{id}"),
        details_regle(&r, &corps),
        &r,
    )
    .await;
    Ok(ok(&r?))
}

pub async fn supprimer_regle(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<i64>,
) -> Reponse {
    let r = depot::supprimer_regle(state.base(), id).await;
    let d = match &r {
        Ok(r) => json!({ "name": r.definition.name, "kind": r.definition.kind }),
        Err(_) => json!({}),
    };
    journal::noter(
        state.base(),
        &p,
        "alert.rule.delete",
        &format!("alert-rule:{id}"),
        d,
        &r,
    )
    .await;
    r?;
    Ok(sans_contenu())
}

pub async fn lister_canaux(State(state): State<AppState>) -> Reponse {
    let a = state.alertes();
    let disponibles: Vec<&str> = GenreCanal::TOUS
        .iter()
        .filter(|g| a.expediteur(**g).is_some())
        .map(|g| g.cle())
        .collect();
    Ok(ok(&json!({
        "channels": depot::canaux(state.base()).await?,
        "available_kinds": disponibles,
        "smtp_configured": state.config().smtp.is_some(),
    })))
}

async fn canal_ecrit(
    state: &AppState,
    id: Option<i64>,
    corps: &[u8],
) -> Result<(modele::Canal, Vec<String>), Erreur> {
    let mut d: DefinitionCanal = lire_json(corps)?;
    modele::nom_valide(&mut d.name).map_err(Erreur::invalide)?;
    let existants = match id {
        Some(id) => {
            depot::exiger_canal(state.base(), id).await?;
            depot::secrets(state.base(), state.coffre(), id).await?
        }
        None => BTreeMap::new(),
    };
    let secrets =
        modele::fusionner_secrets(d.kind, existants, &d.secrets).map_err(Erreur::invalide)?;
    let v = modele::valider_canal(d.kind, &d.config, &secrets, state.config().alertes_prives)
        .map_err(Erreur::invalide)?;
    let scelle = if secrets.is_empty() {
        None
    } else {
        let c = state
            .coffre()
            .ok_or_else(crate::coffre::injection::indisponible)?;
        Some(depot::sceller(c, &secrets))
    };
    let poses: Vec<String> = secrets.keys().cloned().collect();
    let c = depot::ecrire_canal(
        state.base(),
        id,
        depot::EcritureCanal {
            nom: &d.name,
            genre: d.kind,
            actif: d.enabled,
            config: &v.config,
            cible: &v.cible,
            secrets: scelle,
            poses: poses.join(","),
        },
    )
    .await?;
    Ok((c, d.secrets.keys().cloned().collect()))
}

fn details_canal(r: &Result<(modele::Canal, Vec<String>), Erreur>, corps: &[u8]) -> Value {
    match r {
        Ok((c, changes)) => json!({
            "name": c.nom, "kind": c.genre, "enabled": c.actif, "config": c.config,
            "target": c.cible, "secrets_changed": changes,
        }),
        Err(_) => {
            let v: Value = serde_json::from_slice(corps).unwrap_or_default();
            json!({
                "name": v["name"].as_str().map(|k| k.chars().take(100).collect::<String>()),
                "kind": v["kind"].as_str().map(|k| k.chars().take(40).collect::<String>()),
            })
        }
    }
}

pub async fn creer_canal(State(state): State<AppState>, p: Personne, corps: Bytes) -> Reponse {
    let r = canal_ecrit(&state, None, &corps).await;
    let cible = match &r {
        Ok((c, _)) => format!("alert-channel:{}", c.id),
        Err(_) => "alert-channel:new".into(),
    };
    journal::noter(
        state.base(),
        &p,
        "alert.channel.create",
        &cible,
        details_canal(&r, &corps),
        &r,
    )
    .await;
    Ok(cree(&r?.0))
}

pub async fn modifier_canal(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<i64>,
    corps: Bytes,
) -> Reponse {
    let r = canal_ecrit(&state, Some(id), &corps).await;
    journal::noter(
        state.base(),
        &p,
        "alert.channel.update",
        &format!("alert-channel:{id}"),
        details_canal(&r, &corps),
        &r,
    )
    .await;
    Ok(ok(&r?.0))
}

pub async fn supprimer_canal(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<i64>,
) -> Reponse {
    let r = depot::supprimer_canal(state.base(), id).await;
    let d = match &r {
        Ok(c) => json!({ "name": c.nom, "kind": c.genre }),
        Err(_) => json!({}),
    };
    journal::noter(
        state.base(),
        &p,
        "alert.channel.delete",
        &format!("alert-channel:{id}"),
        d,
        &r,
    )
    .await;
    r?;
    Ok(sans_contenu())
}

pub async fn tester_canal(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<i64>,
) -> Reponse {
    let r = async {
        depot::exiger_canal(state.base(), id).await?;
        envoi::envoyer_canal(&state, id, &Envoi::test(), true, Utc::now().timestamp())
            .await
            .map_err(|m| Erreur::new(StatusCode::BAD_GATEWAY, "channel_failed", m))
    }
    .await;
    journal::noter(
        state.base(),
        &p,
        "alert.channel.test",
        &format!("alert-channel:{id}"),
        json!({}),
        &r,
    )
    .await;
    r?;
    Ok(ok(&json!({ "sent": true })))
}

pub async fn lister_silences(State(state): State<AppState>) -> Reponse {
    Ok(ok(
        &json!({ "silences": depot::silences(state.base(), Utc::now().timestamp()).await? }),
    ))
}

pub async fn creer_silence(State(state): State<AppState>, p: Personne, corps: Bytes) -> Reponse {
    let r = async {
        let mut d: DefinitionSilence = lire_json(&corps)?;
        d.valider().map_err(Erreur::invalide)?;
        if let Some(r) = d.rule_id {
            depot::exiger_regle(state.base(), r).await?;
        }
        depot::creer_silence(state.base(), &d, &p.identite.nom, Utc::now().timestamp()).await
    }
    .await;
    let (cible, d) = match &r {
        Ok(s) => (
            format!("alert-silence:{}", s.id),
            json!({"scope": s.scope, "rule_id": s.rule_id, "service": s.service, "until": s.jusqu_a, "reason": s.reason}),
        ),
        Err(_) => ("alert-silence:new".into(), json!({})),
    };
    journal::noter(state.base(), &p, "alert.silence.create", &cible, d, &r).await;
    Ok(cree(&r?))
}

pub async fn supprimer_silence(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<i64>,
) -> Reponse {
    let r = depot::supprimer_silence(state.base(), id).await;
    journal::noter(
        state.base(),
        &p,
        "alert.silence.delete",
        &format!("alert-silence:{id}"),
        json!({}),
        &r,
    )
    .await;
    r?;
    Ok(sans_contenu())
}

pub async fn mise_a_jour(State(state): State<AppState>) -> Reponse {
    Ok(ok(&state.alertes().mise_a_jour().vue()))
}

pub async fn verifier_mise_a_jour(State(state): State<AppState>, p: Personne) -> Reponse {
    let r = async {
        if state.config().mise_a_jour.is_none() {
            return Err(Erreur::conflit(
                "update_check_disabled",
                "vérification de mise à jour désactivée (QUAI_MISE_A_JOUR=false)",
            ));
        }
        let e = super::mise_a_jour::verifier(&state).await;
        state.alertes().noter_mise_a_jour(e.clone());
        Ok(e)
    }
    .await;
    let d = match &r {
        Ok(e) => json!({"latest": e.derniere, "error": e.erreur}),
        Err(_) => json!({}),
    };
    journal::noter(state.base(), &p, "alert.update.check", "quai", d, &r).await;
    Ok(ok(&r?.vue()))
}
