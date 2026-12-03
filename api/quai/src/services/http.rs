use axum::{
    body::Bytes,
    extract::{Path, State},
};
use serde_json::{Value, json};

use super::{Definition, EtatVoulu, Service, actions, depot, nom_valide};
use crate::{
    etat::AppState,
    garde::Personne,
    http::{Erreur, Reponse, cree, lire_json, ok, sans_contenu},
    journal,
    moteur::Conteneur,
};

fn definition(corps: &[u8], nom_attendu: Option<&str>) -> Result<(String, Definition), Erreur> {
    let mut v: Value = lire_json(corps)?;
    let objet = v
        .as_object_mut()
        .ok_or_else(|| Erreur::invalide("objet JSON attendu"))?;
    let nom = match (objet.remove("name"), nom_attendu) {
        (Some(Value::String(n)), Some(a)) if n != a => {
            return Err(Erreur::invalide("name ne correspond pas à l'adresse"));
        }
        (Some(Value::String(n)), _) => n,
        (None, Some(a)) => a.to_string(),
        _ => return Err(Erreur::invalide("name : texte attendu")),
    };
    if !nom_valide(&nom) {
        return Err(Erreur::invalide(
            "name : 1 à 48 caractères parmi a-z, 0-9 et « - », sans « - » au bord",
        ));
    }
    let d: Definition =
        serde_json::from_value(v).map_err(|e| Erreur::invalide(format!("définition : {e}")))?;
    d.valider().map_err(Erreur::invalide)?;
    if d.dependances.iter().any(|x| x.service == nom) {
        return Err(Erreur::invalide(
            "depends_on : un service ne dépend pas de lui-même",
        ));
    }
    Ok((nom, d))
}

pub type Empreintes = std::collections::BTreeMap<String, String>;

pub async fn empreintes(state: &AppState) -> Empreintes {
    crate::coffre::injection::empreintes(state)
        .await
        .unwrap_or_else(|e| {
            tracing::warn!("empreintes du coffre : {}", e.message);
            Empreintes::new()
        })
}

fn avec_conteneurs(s: &Service, conteneurs: Option<&[Conteneur]>, e: &Empreintes) -> Value {
    let mut v = serde_json::to_value(s).unwrap_or_default();
    v["containers"] = match conteneurs {
        Some(cs) => json!(
            cs.iter()
                .filter(|c| c.gere() && c.service() == Some(s.nom.as_str()))
                .map(|c| json!({
                    "id": c.id,
                    "name": c.nom,
                    "state": c.etat,
                    "health": c.sante,
                    "up_to_date": actions::a_jour(s, c, e.get(&s.nom).map(String::as_str)),
                }))
                .collect::<Vec<_>>()
        ),
        None => Value::Null,
    };
    v["legacy_containers"] = match conteneurs {
        Some(cs) => json!(
            super::origine::d_origine(s, cs)
                .into_iter()
                .map(super::origine::resume)
                .collect::<Vec<_>>()
        ),
        None => Value::Null,
    };
    v
}

pub async fn vue(state: &AppState, nom: &str) -> Result<Value, Erreur> {
    let s = depot::exiger(state.base(), nom).await?;
    let conteneurs = conteneurs_si_possible(state).await;
    Ok(avec_conteneurs(
        &s,
        conteneurs.as_deref(),
        &empreintes(state).await,
    ))
}

async fn conteneurs_si_possible(state: &AppState) -> Option<Vec<Conteneur>> {
    match state.moteur().conteneurs().await {
        Ok(c) => Some(c),
        Err(e) => {
            tracing::warn!("Docker : {e}");
            None
        }
    }
}

pub async fn lister(State(state): State<AppState>) -> Reponse {
    let services = depot::lister(state.base()).await?;
    let conteneurs = conteneurs_si_possible(&state).await;
    let e = empreintes(&state).await;
    Ok(ok(&json!({
        "services": services
            .iter()
            .map(|s| avec_conteneurs(s, conteneurs.as_deref(), &e))
            .collect::<Vec<_>>(),
        "docker_available": conteneurs.is_some(),
    })))
}

pub async fn lire(State(state): State<AppState>, Path(nom): Path<String>) -> Reponse {
    Ok(ok(&vue(&state, &nom).await?))
}

pub async fn creer(State(state): State<AppState>, p: Personne, corps: Bytes) -> Reponse {
    let (nom, d) = match definition(&corps, None) {
        Ok(x) => x,
        Err(e) => {
            let cible = format!("service:{}", lire_nom(&corps));
            journal::noter(
                state.base(),
                &p,
                "service.create",
                &cible,
                json!({}),
                &Err::<(), _>(e.clone()),
            )
            .await;
            return Err(e);
        }
    };
    let r = depot::creer(state.base(), &nom, &d).await;
    journal::noter(
        state.base(),
        &p,
        "service.create",
        &format!("service:{nom}"),
        json!({ "image": d.reference() }),
        &r,
    )
    .await;
    Ok(cree(&avec_conteneurs(&r?, Some(&[]), &Empreintes::new())))
}

fn lire_nom(corps: &[u8]) -> String {
    serde_json::from_slice::<Value>(corps)
        .ok()
        .and_then(|v| v["name"].as_str().map(str::to_string))
        .filter(|n| nom_valide(n))
        .unwrap_or_else(|| "?".into())
}

pub async fn modifier(
    State(state): State<AppState>,
    p: Personne,
    Path(nom): Path<String>,
    corps: Bytes,
) -> Reponse {
    let cible = format!("service:{nom}");
    let verrou = state.verrou(&nom);
    let _garde = verrou.lock().await;
    let r = async {
        let avant = depot::exiger(state.base(), &nom).await?;
        let (_, d) = definition(&corps, Some(&nom))?;
        let apres = depot::remplacer(state.base(), &nom, &d).await?;
        Ok::<_, Erreur>((avant, apres))
    }
    .await;
    let details = match &r {
        Ok((avant, apres)) => json!({
            "image": apres.definition.reference(),
            "previous_image": avant.definition.reference(),
            "fingerprint_changed": avant.definition.empreinte() != apres.definition.empreinte(),
        }),
        Err(_) => json!({}),
    };
    journal::noter(state.base(), &p, "service.update", &cible, details, &r).await;
    let (_, apres) = r?;
    let conteneurs = conteneurs_si_possible(&state).await;
    Ok(ok(&avec_conteneurs(
        &apres,
        conteneurs.as_deref(),
        &empreintes(&state).await,
    )))
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct NouvelleImage {
    image: String,
}

pub async fn changer_image(
    State(state): State<AppState>,
    p: Personne,
    Path(nom): Path<String>,
    corps: Bytes,
) -> Reponse {
    let verrou = state.verrou(&nom);
    let _garde = verrou.lock().await;
    let r = async {
        let n: NouvelleImage = lire_json(&corps)?;
        let s = depot::exiger(state.base(), &nom).await?;
        let mut d = s.definition.clone();
        d.image = n.image;
        d.valider().map_err(Erreur::invalide)?;
        let apres = depot::remplacer(state.base(), &nom, &d).await?;
        Ok::<_, Erreur>(apres)
    }
    .await;
    let details = match &r {
        Ok(apres) => json!({ "image": apres.definition.image }),
        Err(_) => json!({}),
    };
    journal::noter(
        state.base(),
        &p,
        "service.image",
        &format!("service:{nom}"),
        details,
        &r,
    )
    .await;
    let apres = r?;
    let conteneurs = conteneurs_si_possible(&state).await;
    Ok(ok(&avec_conteneurs(
        &apres,
        conteneurs.as_deref(),
        &empreintes(&state).await,
    )))
}

pub async fn supprimer(
    State(state): State<AppState>,
    p: Personne,
    Path(nom): Path<String>,
) -> Reponse {
    let verrou = state.verrou(&nom);
    let _garde = verrou.lock().await;
    let r = async {
        depot::exiger(state.base(), &nom).await?;
        let m = state.moteur();
        let cs = actions::conteneurs_du_service(m, &nom).await?;
        if let Some(c) = cs.iter().find(|c| c.etat.tourne()) {
            return Err(Erreur::conflit(
                "service_running",
                format!("{} tourne : arrêter le service d'abord", c.nom),
            ));
        }
        let retires = actions::retirer_conteneurs(m, &nom).await?;
        depot::supprimer(state.base(), &nom).await?;
        if let Err(e) = super::fichiers::retirer(&state.config().dossier_fichiers, &nom) {
            tracing::warn!("fichiers de configuration de {nom} non retirés : {e}");
        }
        if let Err(e) = super::dump::retirer(&state.config().dossier_dumps, &nom) {
            tracing::warn!("dump d'initialisation de {nom} non retiré : {e}");
        }
        Ok(json!({ "removed_containers": retires }))
    }
    .await;
    let details = r.as_ref().cloned().unwrap_or_else(|_| json!({}));
    journal::noter(
        state.base(),
        &p,
        "service.delete",
        &format!("service:{nom}"),
        details,
        &r,
    )
    .await;
    r.map(|_| sans_contenu())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Demarrer,
    Arreter,
    Redemarrer,
}

impl Action {
    fn nom(self) -> &'static str {
        match self {
            Action::Demarrer => "service.start",
            Action::Arreter => "service.stop",
            Action::Redemarrer => "service.restart",
        }
    }
}

async fn agir(state: AppState, p: Personne, nom: String, a: Action) -> Reponse {
    let verrou = state.verrou(&nom);
    let _garde = verrou.lock().await;
    let r = async {
        let s = depot::exiger(state.base(), &nom).await?;
        let m = state.moteur();
        let dependances = match a {
            Action::Arreter => vec![],
            _ => super::dependances::assurer(&state, &s).await?,
        };
        let (resultat, voulu) = match a {
            Action::Demarrer => {
                let ajouts = crate::coffre::injection::ajouts(&state, &s).await?;
                let auth = crate::registre::identifiants_pour(&state, &s.definition.image).await;
                (
                    actions::demarrer(m, &s, &ajouts, auth.as_ref()).await,
                    EtatVoulu::Demarre,
                )
            }
            Action::Arreter => (actions::arreter(m, &s).await, EtatVoulu::Arrete),
            Action::Redemarrer => {
                let ajouts = crate::coffre::injection::ajouts(&state, &s).await?;
                let auth = crate::registre::identifiants_pour(&state, &s.definition.image).await;
                (
                    actions::redemarrer(m, &s, &ajouts, auth.as_ref()).await,
                    EtatVoulu::Demarre,
                )
            }
        };
        let mut detail = resultat?;
        if !s.definition.dependances.is_empty() && a != Action::Arreter {
            detail["dependencies_started"] = json!(dependances);
        }
        depot::regler_etat_voulu(state.base(), &nom, voulu).await?;
        if voulu == EtatVoulu::Demarre {
            crate::proxy::cibles::signaler(&state, &nom).await;
        }
        Ok::<_, Erreur>(detail)
    }
    .await;
    let details = r.as_ref().cloned().unwrap_or_else(|_| json!({}));
    journal::noter(
        state.base(),
        &p,
        a.nom(),
        &format!("service:{nom}"),
        details,
        &r,
    )
    .await;
    let detail = r?;
    let s = depot::exiger(state.base(), &nom).await?;
    let conteneurs = conteneurs_si_possible(&state).await;
    let mut v = avec_conteneurs(&s, conteneurs.as_deref(), &empreintes(&state).await);
    v["action"] = detail;
    Ok(ok(&v))
}

pub async fn demarrer(State(s): State<AppState>, p: Personne, Path(nom): Path<String>) -> Reponse {
    agir(s, p, nom, Action::Demarrer).await
}

pub async fn arreter(State(s): State<AppState>, p: Personne, Path(nom): Path<String>) -> Reponse {
    agir(s, p, nom, Action::Arreter).await
}

pub async fn redemarrer(
    State(s): State<AppState>,
    p: Personne,
    Path(nom): Path<String>,
) -> Reponse {
    agir(s, p, nom, Action::Redemarrer).await
}
