use std::collections::HashMap;

use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::StatusCode,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::Local;
use serde::Deserialize;
use serde_json::{Value, json};
use zeroize::Zeroizing;

use super::{
    Activite, Initialisation,
    cibles::{self, Cible, Saisie},
    destination::{self, Destination, Enregistrement},
    empreinte_cle, execution, generer_cle, index,
    planification::Planification,
    restauration::{self, Demande},
};
use crate::{
    coffre::modele::Valeur,
    deploiement::Auteur,
    etat::AppState,
    garde::Personne,
    http::{Erreur, Reponse, cree, json as reponse_json, lire_json, ok, sans_contenu},
    journal,
};

const LIMITE_DEFAUT: i64 = 20;
const LIMITE_MAX: i64 = 100;

fn accepte(v: &Value) -> axum::response::Response {
    reponse_json(StatusCode::ACCEPTED, v)
}

struct Pages {
    limite: i64,
    avant: i64,
    cible: Option<String>,
}

fn pages(q: &HashMap<String, String>) -> Result<Pages, Erreur> {
    let entier = |k: &str| -> Result<Option<i64>, Erreur> {
        q.get(k)
            .map(|v| {
                v.parse::<i64>()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or_else(|| Erreur::invalide(format!("{k} : entier positif attendu")))
            })
            .transpose()
    };
    Ok(Pages {
        limite: entier("limit")?.unwrap_or(LIMITE_DEFAUT).min(LIMITE_MAX),
        avant: entier("before")?.unwrap_or(i64::MAX),
        cible: q.get("target").filter(|c| !c.is_empty()).cloned(),
    })
}

fn suivant<T>(liste: &mut Vec<T>, limite: i64, id: impl Fn(&T) -> i64) -> Option<i64> {
    if liste.len() as i64 > limite {
        liste.truncate(limite as usize);
        liste.last().map(id)
    } else {
        None
    }
}

fn prochaine(planification: Option<&str>) -> Option<String> {
    planification
        .and_then(|p| Planification::lire(p).ok())
        .and_then(|p| p.prochaine(&Local::now()))
        .map(|d| d.to_rfc3339())
}

async fn enrichir(state: &AppState, c: &Cible) -> Result<Value, Erreur> {
    let mut v = json!(c);
    v["next_run_at"] = json!(
        c.active
            .then(|| prochaine(c.planification.as_deref()))
            .flatten()
    );
    v["last_run"] = json!(execution::derniere(state.base(), &c.nom).await?);
    v["last_snapshot"] = json!(index::dernier(state.base(), &c.nom).await?);
    Ok(v)
}

pub async fn resume(State(state): State<AppState>) -> Reponse {
    let d = destination::lire(state.base()).await?;
    let mut cibles = vec![];
    for c in cibles::lister(state.base()).await? {
        cibles.push(enrichir(&state, &c).await?);
    }
    let verification = &state.config().verification_sauvegardes;
    Ok(ok(&json!({
        "destination": destination::vue(d.as_ref()),
        "total_size": d.as_ref().and_then(|d| d.occupation),
        "snapshots": index::compter(state.base()).await?,
        "targets": cibles,
        "activity": state.sauvegardes().activite(),
        "verify_schedule": verification,
        "next_verify_at": prochaine(Some(verification)),
    })))
}

pub async fn lire_destination(State(state): State<AppState>) -> Reponse {
    let d = destination::lire(state.base()).await?;
    Ok(ok(&destination::vue(d.as_ref())))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaisieDestination {
    endpoint: String,
    region: String,
    bucket: String,
    #[serde(default)]
    prefix: String,
    access_key_id: String,
    #[serde(default)]
    secret_access_key: Option<Valeur>,
    #[serde(default)]
    backup_key: Option<Valeur>,
}

fn decoder_cle(texte: &str) -> Result<Zeroizing<[u8; 32]>, Erreur> {
    let octets = Zeroizing::new(
        STANDARD
            .decode(texte.trim())
            .map_err(|_| Erreur::invalide("backup_key : 32 octets en base64 attendus"))?,
    );
    if octets.len() != 32 {
        return Err(Erreur::invalide(
            "backup_key : 32 octets en base64 attendus",
        ));
    }
    let mut cle = Zeroizing::new([0u8; 32]);
    cle.copy_from_slice(&octets);
    Ok(cle)
}

struct Configuree {
    init: Initialisation,
    importee: bool,
    instantanes: usize,
}

async fn configurer_depot(state: &AppState, corps: &Bytes) -> Result<Configuree, Erreur> {
    let k = destination::coffre(state)?;
    let s: SaisieDestination = lire_json(corps)?;
    let _occupation = state
        .sauvegardes()
        .essayer(Activite::new("configure", None, None))?;
    let scelles = destination::scelles(state.base()).await?;
    let secret = match (&s.secret_access_key, &scelles) {
        (Some(v), _) if !v.texte().is_empty() => Zeroizing::new(v.texte().to_string()),
        (_, Some(sc)) => destination::ouvrir_secret(k, &sc.secret)?,
        _ => {
            return Err(Erreur::invalide(
                "secret_access_key requis à la première configuration",
            ));
        }
    };
    let (cle, importee) = match (&s.backup_key, &scelles) {
        (Some(v), _) => (decoder_cle(v.texte())?, true),
        (None, Some(sc)) => (destination::ouvrir_cle(k, &sc.cle)?, false),
        (None, None) => (generer_cle(), false),
    };
    let d = Destination {
        endpoint: s.endpoint.trim().trim_end_matches('/').to_string(),
        region: s.region.trim().to_string(),
        bucket: s.bucket.trim().to_string(),
        prefixe: s.prefix.trim().trim_matches('/').to_string(),
        access_key_id: s.access_key_id.trim().to_string(),
        empreinte: empreinte_cle(&cle),
        occupation: None,
        occupation_le: None,
        modifie_le: chrono::Utc::now().to_rfc3339(),
    };
    let depot = destination::construire(
        state,
        destination::config_s3(&d, secret.clone()),
        &d.prefixe,
        cle.clone(),
    )?;
    let init = depot
        .initialiser()
        .await
        .map_err(destination::erreur_depot)?;
    let manifestes = depot
        .instantanes(None)
        .await
        .map_err(destination::erreur_depot)?;
    destination::enregistrer(
        state.base(),
        Enregistrement {
            d: &d,
            secret: destination::sceller_secret(k, &secret),
            cle: destination::sceller_cle(k, &cle),
        },
    )
    .await?;
    let instantanes = index::remplacer_tout(state.base(), &manifestes).await?;
    destination::mesurer(state, &depot).await;
    Ok(Configuree {
        init,
        importee,
        instantanes,
    })
}

fn texte_init(i: Initialisation) -> &'static str {
    match i {
        Initialisation::Cree => "created",
        Initialisation::Existant => "existing",
    }
}

pub async fn configurer(State(state): State<AppState>, p: Personne, corps: Bytes) -> Reponse {
    let r = configurer_depot(&state, &corps).await;
    let saisie: Value = serde_json::from_slice(&corps).unwrap_or(Value::Null);
    let mut details = json!({
        "endpoint": saisie["endpoint"].as_str(),
        "region": saisie["region"].as_str(),
        "bucket": saisie["bucket"].as_str(),
        "prefix": saisie["prefix"].as_str(),
        "secret_changed": saisie["secret_access_key"].as_str().is_some_and(|s| !s.is_empty()),
        "imported_key": saisie["backup_key"].is_string(),
    });
    if let Ok(c) = &r {
        details["repository"] = json!(texte_init(c.init));
        details["snapshots"] = json!(c.instantanes);
    }
    journal::noter(
        state.base(),
        &p,
        "backup.destination.update",
        "backup:destination",
        details,
        &r,
    )
    .await;
    let c = r?;
    let d = destination::lire(state.base()).await?;
    Ok(ok(&json!({
        "destination": destination::vue(d.as_ref()),
        "repository": texte_init(c.init),
        "imported_key": c.importee,
        "snapshots": c.instantanes,
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Confirmation {
    #[serde(default)]
    confirm: bool,
}

pub async fn reveler_cle(State(state): State<AppState>, p: Personne, corps: Bytes) -> Reponse {
    let r = async {
        let c: Confirmation = if corps.is_empty() {
            Confirmation { confirm: false }
        } else {
            lire_json(&corps)?
        };
        if !c.confirm {
            return Err(Erreur::invalide(
                "confirmation requise : {\"confirm\": true}",
            ));
        }
        destination::cle(&state).await
    }
    .await;
    let details = match &r {
        Ok((_, empreinte)) => json!({ "key_fingerprint": empreinte }),
        Err(_) => json!({}),
    };
    journal::noter(
        state.base(),
        &p,
        "backup.key.reveal",
        "backup:key",
        details,
        &r,
    )
    .await;
    let (cle, empreinte) = r?;
    Ok(ok(&json!({
        "backup_key": STANDARD.encode(cle.as_slice()),
        "key_fingerprint": empreinte,
    })))
}

pub async fn lister_cibles(State(state): State<AppState>) -> Reponse {
    let mut cibles = vec![];
    for c in cibles::lister(state.base()).await? {
        cibles.push(enrichir(&state, &c).await?);
    }
    Ok(ok(&json!({ "targets": cibles })))
}

async fn verifier_coffre(state: &AppState, v: &cibles::Valide) -> Result<(), Erreur> {
    let Some(p) = &v.postgres else {
        return Ok(());
    };
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM coffre WHERE portee = ? AND cle = ?")
        .bind(&p.mot_de_passe.portee)
        .bind(&p.mot_de_passe.cle)
        .fetch_one(state.base())
        .await?;
    if n == 0 {
        return Err(Erreur::invalide(format!(
            "postgres.password : entrée {}/{} absente du coffre",
            p.mot_de_passe.portee, p.mot_de_passe.cle
        )));
    }
    Ok(())
}

fn details_cible(corps: &Bytes, r: &Result<Cible, Erreur>) -> Value {
    let saisie: Value = serde_json::from_slice(corps).unwrap_or(Value::Null);
    match r {
        Ok(c) => {
            json!({ "name": c.nom, "kind": c.genre, "schedule": c.planification, "enabled": c.active })
        }
        Err(_) => json!({ "name": saisie["name"].as_str(), "kind": saisie["kind"].as_str() }),
    }
}

pub async fn creer_cible(State(state): State<AppState>, p: Personne, corps: Bytes) -> Reponse {
    let r = async {
        let s: Saisie = lire_json(&corps)?;
        let v = cibles::valider(s, None).map_err(Erreur::invalide)?;
        verifier_coffre(&state, &v).await?;
        cibles::creer(state.base(), &v).await
    }
    .await;
    let cible = r
        .as_ref()
        .map(|c| format!("backup:target/{}", c.id))
        .unwrap_or_else(|_| "backup:target".into());
    journal::noter(
        state.base(),
        &p,
        "backup.target.create",
        &cible,
        details_cible(&corps, &r),
        &r,
    )
    .await;
    let c = r?;
    Ok(cree(&enrichir(&state, &c).await?))
}

pub async fn modifier_cible(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<i64>,
    corps: Bytes,
) -> Reponse {
    let r = async {
        let existante = cibles::exiger(state.base(), id).await?;
        let s: Saisie = lire_json(&corps)?;
        let v = cibles::valider(s, Some(&existante)).map_err(Erreur::invalide)?;
        verifier_coffre(&state, &v).await?;
        cibles::remplacer(state.base(), id, &v).await
    }
    .await;
    journal::noter(
        state.base(),
        &p,
        "backup.target.update",
        &format!("backup:target/{id}"),
        details_cible(&corps, &r),
        &r,
    )
    .await;
    let c = r?;
    Ok(ok(&enrichir(&state, &c).await?))
}

pub async fn supprimer_cible(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<i64>,
) -> Reponse {
    let r = async {
        let c = cibles::exiger(state.base(), id).await?;
        cibles::supprimer(state.base(), id).await?;
        Ok::<_, Erreur>(c)
    }
    .await;
    let details = match &r {
        Ok(c) => json!({ "name": c.nom, "kind": c.genre }),
        Err(_) => json!({}),
    };
    journal::noter(
        state.base(),
        &p,
        "backup.target.delete",
        &format!("backup:target/{id}"),
        details,
        &r,
    )
    .await;
    r.map(|_| sans_contenu())
}

pub async fn lancer(State(state): State<AppState>, p: Personne, Path(id): Path<i64>) -> Reponse {
    let r = async {
        let c = cibles::exiger(state.base(), id).await?;
        if destination::lire(state.base()).await?.is_none() {
            return Err(destination::non_configuree());
        }
        let occupation = state.sauvegardes().essayer(execution::activite(&c))?;
        let (e, _tache) = execution::lancer(
            &state,
            occupation,
            c,
            execution::Declenchement::Manuel,
            Some(&Auteur::from(&p)),
        )
        .await?;
        Ok(e)
    }
    .await;
    let details = match &r {
        Ok(e) => json!({ "run": e.id, "name": e.cible }),
        Err(_) => json!({}),
    };
    journal::noter(
        state.base(),
        &p,
        "backup.run",
        &format!("backup:target/{id}"),
        details,
        &r,
    )
    .await;
    Ok(accepte(&json!({ "run": r? })))
}

pub async fn lister_executions(
    State(state): State<AppState>,
    Query(q): Query<HashMap<String, String>>,
) -> Reponse {
    let p = pages(&q)?;
    let mut liste =
        execution::lister(state.base(), p.cible.as_deref(), p.limite + 1, p.avant).await?;
    let next = suivant(&mut liste, p.limite, |e| e.id);
    Ok(ok(&json!({ "runs": liste, "next": next })))
}

pub async fn lire_execution(State(state): State<AppState>, Path(id): Path<i64>) -> Reponse {
    Ok(ok(&execution::exiger(state.base(), id).await?))
}

pub async fn lister_instantanes(
    State(state): State<AppState>,
    Query(q): Query<HashMap<String, String>>,
) -> Reponse {
    let cible = q.get("target").filter(|c| !c.is_empty());
    Ok(ok(&json!({
        "snapshots": index::lister(state.base(), cible.map(String::as_str)).await?,
    })))
}

pub async fn lire_instantane(State(state): State<AppState>, Path(id): Path<String>) -> Reponse {
    Ok(ok(&index::exiger(state.base(), &id).await?))
}

pub async fn resynchroniser(State(state): State<AppState>, p: Personne) -> Reponse {
    let r = async {
        let _occupation = state
            .sauvegardes()
            .essayer(Activite::new("refresh", None, None))?;
        let depot = destination::ouvrir(&state).await?;
        let manifestes = depot
            .instantanes(None)
            .await
            .map_err(destination::erreur_depot)?;
        let n = index::remplacer_tout(state.base(), &manifestes).await?;
        destination::mesurer(&state, &depot).await;
        Ok::<_, Erreur>(n)
    }
    .await;
    let details = match &r {
        Ok(n) => json!({ "snapshots": n }),
        Err(_) => json!({}),
    };
    journal::noter(
        state.base(),
        &p,
        "backup.refresh",
        "backup:destination",
        details,
        &r,
    )
    .await;
    Ok(ok(&json!({ "snapshots": r? })))
}

pub async fn verifier(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
) -> Reponse {
    let r = async {
        let i = index::exiger(state.base(), &id).await?;
        if destination::lire(state.base()).await?.is_none() {
            return Err(destination::non_configuree());
        }
        let occupation =
            state
                .sauvegardes()
                .essayer(Activite::new("verify", Some(&i.cible), Some(&i.id)))?;
        execution::lancer_verification(&state, occupation, i.cible.clone(), i.id.clone());
        Ok(i)
    }
    .await;
    let details = match &r {
        Ok(i) => json!({ "target": i.cible }),
        Err(_) => json!({}),
    };
    journal::noter(
        state.base(),
        &p,
        "backup.verify",
        &format!("backup:snapshot/{id}"),
        details,
        &r,
    )
    .await;
    let i = r?;
    Ok(accepte(
        &json!({ "snapshot": i.id, "target": i.cible, "verifying": true }),
    ))
}

pub async fn restaurer(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    corps: Bytes,
) -> Reponse {
    let r = async {
        let d: Demande = lire_json(&corps)?;
        let i = index::exiger(state.base(), &id).await?;
        let plan = restauration::preparer(&i, &d)?;
        if destination::lire(state.base()).await?.is_none() {
            return Err(destination::non_configuree());
        }
        let occupation = state.sauvegardes().essayer(restauration::activite(&i))?;
        let (r, _tache) =
            restauration::lancer(&state, occupation, i, plan, &Auteur::from(&p)).await?;
        Ok(r)
    }
    .await;
    let saisie: Value = serde_json::from_slice(&corps).unwrap_or(Value::Null);
    let details = match &r {
        Ok(x) => {
            json!({ "restore": x.id, "target": x.cible, "element": x.element, "mode": x.mode, "destination": x.destination })
        }
        Err(_) => json!({ "element": saisie["element"].as_str(), "mode": saisie["mode"].as_str() }),
    };
    journal::noter(
        state.base(),
        &p,
        "backup.restore",
        &format!("backup:snapshot/{id}"),
        details,
        &r,
    )
    .await;
    Ok(accepte(&json!({ "restore": r? })))
}

pub async fn lister_restaurations(
    State(state): State<AppState>,
    Query(q): Query<HashMap<String, String>>,
) -> Reponse {
    let p = pages(&q)?;
    let mut liste = restauration::lister(state.base(), p.limite + 1, p.avant).await?;
    let next = suivant(&mut liste, p.limite, |r| r.id);
    Ok(ok(&json!({ "restores": liste, "next": next })))
}

pub async fn lire_restauration(State(state): State<AppState>, Path(id): Path<i64>) -> Reponse {
    Ok(ok(&restauration::exiger(state.base(), id).await?))
}
