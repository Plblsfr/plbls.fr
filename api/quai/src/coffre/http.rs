use std::collections::{BTreeMap, HashMap};

use axum::{
    body::Bytes,
    extract::{Path, Query, State},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::SqliteConnection;

use super::{
    chiffrement::Coffre,
    depot,
    import::{self, Decision},
    injection::indisponible,
    modele::{COMMUN, Etat, cle_valide, portee_valide},
    operations::{EcartPortee, Operation, Simulation, ecarts, simuler},
    redeploiement::redeployer_tous,
};
use crate::{
    droits::Droit,
    etat::AppState,
    garde::Personne,
    http::{Erreur, Reponse, lire_json, ok},
    journal,
};

const OPERATIONS_MAX: usize = 500;
const RESULTATS_MAX: usize = 200;
const TEXTE_MAX: usize = 1024 * 1024;
pub const VERROU: &str = "@coffre";

pub(crate) fn coffre(state: &AppState) -> Result<&Coffre, Erreur> {
    state.coffre().ok_or_else(indisponible)
}

fn maintenant() -> String {
    chrono::Utc::now().to_rfc3339()
}

fn genre(portee: &str) -> &'static str {
    if portee == COMMUN {
        "common"
    } else {
        "service"
    }
}

fn utilisateurs(etat: &Etat, portee: &str, cle: &str) -> Vec<String> {
    if portee == COMMUN {
        etat.heritiers(cle)
            .filter(|s| etat.services.contains(*s) && etat.entree(s, cle).is_none())
            .map(str::to_string)
            .collect()
    } else if etat.services.contains(portee) {
        vec![portee.to_string()]
    } else {
        vec![]
    }
}

fn heritiers(etat: &Etat, portee: &str, cle: &str) -> Vec<String> {
    if portee != COMMUN {
        return vec![];
    }
    etat.heritiers(cle)
        .filter(|s| etat.services.contains(*s))
        .map(str::to_string)
        .collect()
}

pub(crate) struct Brouillon {
    pub(crate) avant: Etat,
    lignes: Vec<depot::Ligne>,
    simulation: Simulation,
}

impl Brouillon {
    pub(crate) async fn charger(
        c: &mut SqliteConnection,
        coffre: &Coffre,
        sub: &str,
    ) -> Result<Self, Erreur> {
        let avant = depot::charger_sur(c, Some(coffre)).await?;
        let lignes = depot::brouillon(c, coffre, sub).await?;
        let ops: Vec<(i64, Operation)> =
            lignes.iter().map(|l| (l.id, l.operation.clone())).collect();
        let simulation = simuler(&avant, &ops, &maintenant());
        Ok(Self {
            avant,
            lignes,
            simulation,
        })
    }

    pub(crate) fn apres(&self) -> &Etat {
        &self.simulation.application.etat
    }

    fn ecarts(&self) -> Vec<EcartPortee> {
        ecarts(&self.avant, &self.simulation.application)
    }

    pub(crate) fn vue(&self) -> Value {
        let e = self.ecarts();
        json!({
            "operations": self.lignes.iter().map(|l| {
                let mut v = serde_json::to_value(&l.operation).unwrap_or_default();
                v["id"] = json!(l.id);
                v["created_at"] = json!(l.cree_le);
                if matches!(l.operation, Operation::Set { .. }) {
                    v["has_value"] = json!(l.operation.valeur().is_some());
                }
                v
            }).collect::<Vec<_>>(),
            "changes": e.iter().map(|p| p.changes.len()).sum::<usize>(),
            "scopes": e,
            "services": self.avant.services_concernes(self.apres()),
            "errors": self.simulation.erreurs.iter()
                .map(|(id, m)| json!({ "operation": id, "message": m }))
                .collect::<Vec<_>>(),
        })
    }
}

pub async fn resume(State(state): State<AppState>, p: Personne) -> Reponse {
    let etat = depot::charger(state.base(), None).await?;
    let brouillon = match state.coffre() {
        Some(k) if p.droits.a(Droit::Administrer) => {
            let mut c = state.base().acquire().await?;
            Some(Brouillon::charger(&mut c, k, p.sub()).await?)
        }
        _ => None,
    };
    let par_portee: BTreeMap<String, usize> = brouillon
        .as_ref()
        .map(|b| {
            b.ecarts()
                .into_iter()
                .map(|e| (e.scope, e.changes.len()))
                .collect()
        })
        .unwrap_or_default();
    let mut portees: Vec<String> = etat.portees().into_iter().collect();
    portees.sort_by_key(|p| p != COMMUN);
    Ok(ok(&json!({
        "scopes": portees.iter().map(|s| {
            let propres: Vec<_> = etat.de_la_portee(s).collect();
            json!({
                "scope": s,
                "kind": genre(s),
                "service_exists": s == COMMUN || etat.services.contains(s),
                "variables": propres.len(),
                "secrets": propres.iter().filter(|(_, e)| e.secret).count(),
                "inherited": if s == COMMUN { 0 } else {
                    etat.heritees(s).filter(|k| etat.entree(COMMUN, k).is_some() && etat.entree(s, k).is_none()).count()
                },
                "draft_changes": par_portee.get(s.as_str()).copied().unwrap_or(0),
            })
        }).collect::<Vec<_>>(),
        "draft": brouillon.as_ref().map(|b| json!({
            "changes": par_portee.values().sum::<usize>(),
            "services": b.avant.services_concernes(b.apres()),
        })),
    })))
}

fn verifier_portee(etat: &Etat, portee: &str) -> Result<(), Erreur> {
    if portee_valide(portee) && etat.portees().contains(portee) {
        Ok(())
    } else {
        Err(Erreur::introuvable(format!("portée {portee} inconnue")))
    }
}

pub async fn portee(State(state): State<AppState>, Path(portee): Path<String>) -> Reponse {
    let etat = depot::charger(state.base(), None).await?;
    verifier_portee(&etat, &portee)?;
    let entrees: Vec<Value> = etat
        .de_la_portee(&portee)
        .map(|(k, e)| {
            json!({
                "key": k,
                "value": (!e.secret).then(|| e.valeur.texte()),
                "secret": e.secret,
                "injection": e.injection,
                "description": e.description,
                "created_at": e.cree_le,
                "updated_at": e.modifie_le,
                "rotated_at": e.tourne_le,
                "used_by": utilisateurs(&etat, &portee, k),
                "inherited_by": heritiers(&etat, &portee, k),
            })
        })
        .collect();
    let heritees: Vec<Value> = if portee == COMMUN {
        vec![]
    } else {
        etat.heritees(&portee)
            .map(|k| {
                let c = etat.entree(COMMUN, k);
                json!({
                    "key": k,
                    "from": COMMUN,
                    "available": c.is_some(),
                    "overridden": etat.entree(&portee, k).is_some(),
                    "secret": c.is_some_and(|e| e.secret),
                    "value": c.filter(|e| !e.secret).map(|e| e.valeur.texte()),
                    "injection": c.map(|e| e.injection),
                    "description": c.map(|e| e.description.as_str()),
                })
            })
            .collect()
    };
    Ok(ok(&json!({
        "scope": portee,
        "kind": genre(&portee),
        "service_exists": portee == COMMUN || etat.services.contains(&portee),
        "variables": entrees.len(),
        "secrets": etat.de_la_portee(&portee).filter(|(_, e)| e.secret).count(),
        "entries": entrees,
        "inherited": heritees,
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Confirmation {
    #[serde(default)]
    confirm: bool,
}

pub async fn reveler(
    State(state): State<AppState>,
    p: Personne,
    Path((portee, cle)): Path<(String, String)>,
    corps: Bytes,
) -> Reponse {
    let cible = format!("vault:{portee}/{cle}");
    let r = async {
        let k = coffre(&state)?;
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
        if !portee_valide(&portee) || !cle_valide(&cle) {
            return Err(Erreur::introuvable("clé inconnue"));
        }
        depot::lire_entree(state.base(), k, &portee, &cle)
            .await?
            .ok_or_else(|| Erreur::introuvable(format!("{portee} n'a pas de clé {cle}")))
    }
    .await;
    let details = match &r {
        Ok(e) => json!({ "secret": e.secret }),
        Err(_) => json!({}),
    };
    journal::noter(state.base(), &p, "vault.reveal", &cible, details, &r).await;
    let e = r?;
    Ok(ok(&json!({
        "scope": portee,
        "key": cle,
        "secret": e.secret,
        "value": e.valeur.texte(),
    })))
}

pub async fn rechercher(
    State(state): State<AppState>,
    Query(q): Query<HashMap<String, String>>,
) -> Reponse {
    let terme = q
        .get("q")
        .map(|t| t.trim().to_lowercase())
        .filter(|t| !t.is_empty())
        .ok_or_else(|| Erreur::invalide("q : texte à chercher attendu"))?;
    let etat = depot::charger(state.base(), None).await?;
    let mut resultats = vec![];
    for ((portee, cle), e) in &etat.entrees {
        let mut trouves = vec![];
        if cle.to_lowercase().contains(&terme) {
            trouves.push("key");
        }
        if !e.secret && e.valeur.texte().to_lowercase().contains(&terme) {
            trouves.push("value");
        }
        if portee.contains(&terme) {
            trouves.push("scope");
        }
        if trouves.is_empty() {
            continue;
        }
        resultats.push(json!({
            "scope": portee,
            "kind": genre(portee),
            "key": cle,
            "secret": e.secret,
            "value": (!e.secret).then(|| e.valeur.texte()),
            "matches": trouves,
            "used_by": utilisateurs(&etat, portee, cle),
        }));
    }
    let tronque = resultats.len() > RESULTATS_MAX;
    resultats.truncate(RESULTATS_MAX);
    let services: Vec<&String> = etat
        .services
        .iter()
        .filter(|s| s.contains(&terme))
        .collect();
    Ok(ok(&json!({
        "results": resultats,
        "services": services,
        "truncated": tronque,
    })))
}

pub async fn brouillon(State(state): State<AppState>, p: Personne) -> Reponse {
    let k = coffre(&state)?;
    let mut c = state.base().acquire().await?;
    Ok(ok(&Brouillon::charger(&mut c, k, p.sub()).await?.vue()))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ajout {
    operations: Vec<Operation>,
}

fn resume_ops(ops: &[Operation]) -> Value {
    json!(
        ops.iter()
            .map(|o| serde_json::to_value(o).unwrap_or_default())
            .collect::<Vec<_>>()
    )
}

pub async fn ajouter(State(state): State<AppState>, p: Personne, corps: Bytes) -> Reponse {
    let r = async {
        let k = coffre(&state)?;
        let a: Ajout = lire_json(&corps)?;
        if a.operations.is_empty() || a.operations.len() > OPERATIONS_MAX {
            return Err(Erreur::invalide(format!(
                "operations : de 1 à {OPERATIONS_MAX} opérations"
            )));
        }
        for (i, op) in a.operations.iter().enumerate() {
            op.verifier()
                .map_err(|e| Erreur::invalide(format!("operations[{i}] : {e}")))?;
        }
        depot::ajouter(state.base(), k, p.sub(), &a.operations).await?;
        Ok((k, a.operations))
    }
    .await;
    let details = match &r {
        Ok((_, ops)) => json!({ "operations": resume_ops(ops) }),
        Err(_) => json!({}),
    };
    journal::noter(
        state.base(),
        &p,
        "vault.draft.add",
        "vault:draft",
        details,
        &r,
    )
    .await;
    let (k, _) = r?;
    let mut c = state.base().acquire().await?;
    Ok(ok(&Brouillon::charger(&mut c, k, p.sub()).await?.vue()))
}

pub async fn abandonner(State(state): State<AppState>, p: Personne) -> Reponse {
    let r = async {
        let mut c = state.base().acquire().await?;
        depot::abandonner(&mut c, p.sub()).await
    }
    .await;
    let details = match &r {
        Ok(n) => json!({ "operations": n }),
        Err(_) => json!({}),
    };
    journal::noter(
        state.base(),
        &p,
        "vault.draft.discard",
        "vault:draft",
        details,
        &r,
    )
    .await;
    Ok(ok(&json!({ "discarded": r? })))
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Application {
    #[serde(default)]
    redeploy: bool,
}

pub async fn appliquer(State(state): State<AppState>, p: Personne, corps: Bytes) -> Reponse {
    let verrou = state.verrou(VERROU);
    let garde = verrou.lock().await;
    let r = async {
        let k = coffre(&state)?;
        let demande: Application = if corps.is_empty() {
            Application::default()
        } else {
            lire_json(&corps)?
        };
        let mut tx = state.base().begin_with("BEGIN IMMEDIATE").await?;
        let b = Brouillon::charger(&mut tx, k, p.sub()).await?;
        if b.lignes.is_empty() {
            return Err(Erreur::conflit("draft_empty", "brouillon vide"));
        }
        if let Some((id, m)) = b.simulation.erreurs.first() {
            return Err(Erreur::conflit(
                "draft_conflict",
                format!("opération {id} inapplicable : {m}"),
            ));
        }
        depot::ecrire(&mut tx, k, &b.avant, b.apres()).await?;
        depot::abandonner(&mut tx, p.sub()).await?;
        tx.commit().await?;
        state.journaux().invalider_masque();
        Ok((
            b.ecarts(),
            b.avant.services_concernes(b.apres()),
            demande.redeploy,
        ))
    }
    .await;
    let details = match &r {
        Ok((e, services, redeployer)) => json!({
            "scopes": e.iter().map(|p| json!({
                "scope": p.scope,
                "keys": p.changes.iter().map(|c| json!({ "key": c.key, "change": c.change })).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "services": services,
            "redeploy": redeployer,
        }),
        Err(_) => json!({}),
    };
    journal::noter(state.base(), &p, "vault.apply", "vault:draft", details, &r).await;
    let (e, services, redeployer) = r?;
    drop(garde);
    let redeploiement = if redeployer {
        Some(
            redeployer_tous(
                &crate::deploiement::redeploiement::ParStrategie,
                &state,
                &p,
                &services,
            )
            .await,
        )
    } else {
        None
    };
    Ok(ok(&json!({
        "applied": e.iter().map(|p| p.changes.len()).sum::<usize>(),
        "scopes": e,
        "services": services,
        "redeploy": redeploiement,
    })))
}

fn vrai() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Collage {
    scope: String,
    text: String,
    #[serde(default = "vrai")]
    detect_secrets: bool,
    #[serde(default)]
    decisions: BTreeMap<String, Decision>,
}

async fn preparer_collage(
    state: &AppState,
    p: &Personne,
    corps: &[u8],
) -> Result<(Collage, Brouillon, import::Analyse), Erreur> {
    let k = coffre(state)?;
    let c: Collage = lire_json(corps)?;
    if c.text.len() > TEXTE_MAX {
        return Err(Erreur::invalide("text : 1 Mio au plus"));
    }
    let mut conn = state.base().acquire().await?;
    let b = Brouillon::charger(&mut conn, k, p.sub()).await?;
    let apres = b.apres();
    if !portee_valide(&c.scope) || !(c.scope == COMMUN || apres.services.contains(&c.scope)) {
        return Err(Erreur::introuvable(format!("service {} inconnu", c.scope)));
    }
    let analyse = import::analyser(&c.text);
    Ok((c, b, analyse))
}

pub async fn apercu(State(state): State<AppState>, p: Personne, corps: Bytes) -> Reponse {
    let (c, b, a) = preparer_collage(&state, &p, &corps).await?;
    let mut entrees = import::apercu(b.apres(), &c.scope, &a, c.detect_secrets);
    let etait_secret = |k: &str| {
        [c.scope.as_str(), COMMUN]
            .iter()
            .any(|p| b.avant.entree(p, k).is_some_and(|e| e.secret))
    };
    for e in entrees.iter_mut().filter(|e| etait_secret(&e.key)) {
        e.value = None;
        e.previous_value = None;
    }
    let compte = |s: &str| entrees.iter().filter(|e| e.status == s).count();
    Ok(ok(&json!({
        "scope": c.scope,
        "summary": {
            "new": compte("new"),
            "changed": compte("changed"),
            "same": compte("same"),
            "to_decide": compte("to_decide"),
        },
        "entries": entrees,
        "errors": a.erreurs,
        "warnings": a.avertissements,
        "ignored_lines": a.ignorees,
    })))
}

pub async fn importer(State(state): State<AppState>, p: Personne, corps: Bytes) -> Reponse {
    let mut cible = "vault:?".to_string();
    let r = async {
        let (c, b, a) = preparer_collage(&state, &p, &corps).await?;
        cible = format!("vault:{}", c.scope);
        let ops = import::operations(b.apres(), &c.scope, &a, c.detect_secrets, &c.decisions)
            .map_err(Erreur::invalide)?;
        if !ops.is_empty() {
            depot::ajouter(state.base(), coffre(&state)?, p.sub(), &ops).await?;
        }
        Ok(ops)
    }
    .await;
    let details = match &r {
        Ok(ops) => json!({ "operations": resume_ops(ops) }),
        Err(_) => json!({}),
    };
    journal::noter(state.base(), &p, "vault.import", &cible, details, &r).await;
    let ops = r?;
    let k = coffre(&state)?;
    let mut c = state.base().acquire().await?;
    let mut v = Brouillon::charger(&mut c, k, p.sub()).await?.vue();
    v["added"] = json!(ops.len());
    Ok(ok(&v))
}
