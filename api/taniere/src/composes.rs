use std::collections::{BTreeMap, BTreeSet};

use axum::{body::Bytes, extract::State, http::StatusCode, response::Response};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::json;
use serde_norway::{Mapping, Value};
use sha2::{Digest, Sha256};

use crate::{
    coolify::{Genre, Ressource, Variable},
    deploiement::{indisponible, nom_court},
    entree::Entrant,
    etat::AppState,
    http::{corps, erreur, invalide, ok, sans_contenu},
    lecture::{self, acces},
    variables::{en_attente, retenir},
};

const CACHEE: &str = "valeur cachée";

#[derive(Debug, PartialEq, Serialize)]
struct Ecart {
    path: Vec<String>,
    kind: &'static str,
    before: Vec<String>,
    after: Vec<String>,
}

fn texte(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        _ => serde_json::to_string(v).unwrap_or_default(),
    }
}

fn lignes(v: &Value) -> Vec<String> {
    match v {
        Value::Null => Vec::new(),
        Value::Sequence(l) => l.iter().map(texte).collect(),
        Value::Mapping(m) if m.is_empty() => Vec::new(),
        Value::Mapping(_) => serde_norway::to_string(v)
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect(),
        _ => vec![texte(v)],
    }
}

fn lire(compose: &str) -> Option<Value> {
    let mut v: Value = serde_norway::from_str(compose).ok()?;
    v.apply_merge().ok()?;
    for (_, service) in v.get_mut("services")?.as_mapping_mut()? {
        for cle in ["environment", "networks"] {
            let Some(place) = service.get_mut(cle) else {
                continue;
            };
            if let Value::Sequence(l) = place {
                let paires = l.iter().map(|e| {
                    let e = texte(e);
                    match e.split_once('=').filter(|_| cle == "environment") {
                        Some((k, v)) => (k.into(), v.into()),
                        None => (e.into(), Value::Null),
                    }
                });
                *place = Value::Mapping(paires.collect());
            }
        }
    }
    Some(v)
}

fn comparer(chemin: &[String], a: Option<&Value>, b: Option<&Value>, ecarts: &mut Vec<Ecart>) {
    if let (Some(Value::Mapping(ma)), Some(Value::Mapping(mb))) = (a, b) {
        let neuves = mb.keys().filter(|k| !ma.contains_key(*k));
        for k in ma.keys().chain(neuves) {
            let suite = [chemin, &[texte(k)]].concat();
            comparer(&suite, ma.get(k), mb.get(k), ecarts);
        }
        return;
    }
    let (mut before, mut after) = (
        a.map(lignes).unwrap_or_default(),
        b.map(lignes).unwrap_or_default(),
    );
    let kind = match (a, b) {
        (None, _) => "added",
        (_, None) => "removed",
        _ if before == after => return,
        _ => "changed",
    };
    if let (Some(Value::Sequence(_)), Some(Value::Sequence(_))) = (a, b) {
        let garder = |l: &[String], autre: &[String]| -> Vec<String> {
            l.iter().filter(|e| !autre.contains(e)).cloned().collect()
        };
        let (moins, plus) = (garder(&before, &after), garder(&after, &before));
        if !moins.is_empty() || !plus.is_empty() {
            (before, after) = (moins, plus);
        }
    }
    ecarts.push(Ecart {
        path: chemin.to_vec(),
        kind,
        before,
        after,
    });
}

fn cacher(avant: &mut Value, apres: &Value, secret: impl Fn(&str) -> bool) {
    let Some(services) = avant.get_mut("services").and_then(Value::as_mapping_mut) else {
        return;
    };
    for (nom, service) in services {
        let futur = apres
            .get("services")
            .and_then(|s| s.get(nom))
            .and_then(|s| s.get("environment"));
        let Some(env) = service
            .get_mut("environment")
            .and_then(Value::as_mapping_mut)
        else {
            continue;
        };
        for (k, v) in env {
            let t = texte(v);
            let pareille = futur.and_then(|f| f.get(k)).is_some_and(|f| texte(f) == t);
            if !t.is_empty() && !t.contains('$') && !pareille && secret(&texte(k)) {
                *v = CACHEE.into();
            }
        }
    }
}

fn perdus(avant: &Value, apres: &Value) -> Vec<String> {
    let vide = Mapping::new();
    let cles = |v: &'_ Value, s: &str| -> BTreeSet<String> {
        let m = v.get(s).and_then(Value::as_mapping).unwrap_or(&vide);
        m.keys().map(texte).collect()
    };
    [
        ("services", "service"),
        ("volumes", "volume"),
        ("networks", "réseau"),
    ]
    .iter()
    .flat_map(|(section, mot)| {
        let restent = cles(apres, section);
        cles(avant, section)
            .into_iter()
            .filter(move |k| !restent.contains(k))
            .map(move |k| format!("{mot} {k}"))
    })
    .collect()
}

fn manquantes<'a>(compose: &str, posees: impl Iterator<Item = &'a Variable>) -> Vec<String> {
    let remplies: BTreeSet<&str> = posees
        .filter(|v| v.verrouillee || v.valeur.as_ref().is_some_and(|v| !v.is_empty()))
        .map(|v| v.nom.as_str())
        .collect();
    let exigees = Regex::new(r"\$\{([A-Za-z_][A-Za-z0-9_]*):?\?").expect("motif");
    exigees
        .captures_iter(compose)
        .map(|c| c[1].to_string())
        .filter(|n| !remplies.contains(n.as_str()))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn empreinte(avant: &str, apres: &str) -> String {
    let h = Sha256::new()
        .chain_update(Sha256::digest(avant))
        .chain_update(Sha256::digest(apres));
    URL_SAFE_NO_PAD.encode(h.finalize())
}

fn lisible(r: &Ressource) -> Result<&str, Response> {
    r.compose.as_deref().ok_or_else(|| {
        indisponible(
            "Le jeton de Coolify ne peut pas lire les composes : il lui faut le droit « read:sensitive ».",
        )
    })
}

fn sans_github(m: String) -> Response {
    erreur(StatusCode::BAD_GATEWAY, "depot", &m)
}

pub async fn lister(State(state): State<AppState>) -> Result<Response, Response> {
    let (_, depot) = acces(&state)?;
    let (lecture, chemins) = tokio::try_join!(lecture::fraiche(&state), async {
        depot.chemins_composes().await.map_err(sans_github)
    })?;
    let (relies, absents): (BTreeMap<_, _>, BTreeMap<_, _>) =
        chemins.into_iter().partition(|(s, _)| {
            lecture
                .poses
                .get(s)
                .is_some_and(|p| p.ressource.genre == Genre::Service)
        });
    let neufs = depot.composes(relies).await.map_err(sans_github)?;
    let secret = |nom: &str| lecture.reference.fiches.get(nom).is_none_or(|f| f.secret);
    let mut composes = Vec::new();
    for (service, (chemin, neuf)) in &neufs {
        let pose = &lecture.poses[service];
        let actuel = lisible(&pose.ressource)?;
        let apres =
            lire(neuf).ok_or_else(|| sans_github(format!("{chemin} n'est pas un compose.")))?;
        let mut ecarts = Vec::new();
        let perdus = if let Some(mut avant) = lire(actuel) {
            cacher(&mut avant, &apres, secret);
            comparer(&[], Some(&avant), Some(&apres), &mut ecarts);
            perdus(&avant, &apres)
        } else {
            comparer(&[], None, Some(&apres), &mut ecarts);
            vec!["le compose actuel, que Tanière ne sait pas lire".into()]
        };
        if ecarts.is_empty() {
            continue;
        }
        composes.push(json!({
            "service": service,
            "path": chemin,
            "seen": empreinte(actuel, neuf),
            "changes": ecarts,
            "lost": perdus,
            "missing": manquantes(neuf, pose.variables.values()),
        }));
    }
    Ok(ok(&json!({
        "composes": composes,
        "absent": absents.keys().collect::<Vec<_>>(),
        "pending": en_attente(&state, &lecture.poses).await?,
    })))
}

#[derive(Deserialize)]
struct Demande {
    seen: BTreeMap<String, String>,
}

pub async fn enregistrer(
    State(state): State<AppState>,
    Entrant(admin): Entrant,
    octets: Bytes,
) -> Result<Response, Response> {
    let Demande { seen } = corps(&octets, "composes attendus")?;
    if seen.is_empty() {
        return Err(invalide("aucun compose"));
    }
    let (coolify, depot) = acces(&state)?;
    let (liste, mut chemins) = tokio::try_join!(
        async { coolify.lister().await.map_err(|m| indisponible(&m)) },
        async { depot.chemins_composes().await.map_err(sans_github) }
    )?;
    chemins.retain(|s, _| seen.contains_key(s));
    let mut ressources = Vec::new();
    for service in seen.keys() {
        let r = liste
            .iter()
            .find(|r| nom_court(&r.nom) == *service)
            .filter(|r| r.genre == Genre::Service && chemins.contains_key(service))
            .ok_or_else(|| invalide(&format!("{service} n'a pas de compose à écrire.")))?;
        ressources.push(r);
    }
    let neufs = depot.composes(chemins).await.map_err(sans_github)?;
    let mut ecritures = Vec::new();
    for ((service, vu), r) in seen.iter().zip(ressources) {
        let (_, neuf) = &neufs[service];
        if empreinte(lisible(r)?, neuf) != *vu {
            return Err(erreur(
                StatusCode::CONFLICT,
                "changed",
                &format!(
                    "Le compose de {service} a changé depuis l'affichage. Rien n'a été enregistré, relis les changements."
                ),
            ));
        }
        let posees = coolify.variables(r).await.map_err(|m| indisponible(&m))?;
        let manquent = manquantes(neuf, posees.iter());
        if !manquent.is_empty() {
            return Err(invalide(&format!(
                "{service} attend d'abord une valeur pour {}. Rien n'a été enregistré.",
                manquent.join(", ")
            )));
        }
        ecritures.push((service, r, neuf));
    }
    let mut faits: Vec<&str> = Vec::new();
    for (service, r, neuf) in ecritures {
        coolify.ecrire_compose(r, neuf).await.map_err(|m| {
            let deja = if faits.is_empty() {
                "Rien n'a été changé avant.".to_string()
            } else {
                format!("Déjà enregistré : {}.", faits.join(", "))
            };
            indisponible(&format!(
                "Le compose de {service} n'a pas été enregistré : {m} {deja}"
            ))
        })?;
        tracing::info!(par = %admin.sub, service = %service, "compose enregistré");
        retenir(&state, service).await?;
        faits.push(service);
    }
    Ok(sans_contenu())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ecarts(avant: &str, apres: &str) -> Vec<(String, &'static str, String, String)> {
        let (mut a, b) = (lire(avant).unwrap(), lire(apres).unwrap());
        cacher(&mut a, &b, |n| n != "PORT");
        let mut l = Vec::new();
        comparer(&[], Some(&a), Some(&b), &mut l);
        l.into_iter()
            .map(|e| {
                (
                    e.path.join(" "),
                    e.kind,
                    e.before.join("|"),
                    e.after.join("|"),
                )
            })
            .collect()
    }

    #[test]
    fn l_ecriture_ne_compte_pas_mais_le_sens_oui() {
        let a = "services:\n  un:\n    image: x:1\n    expose: [\"8080\"]\n    environment: [PORT=80]\n    networks: [n, local]\nnetworks:\n  n: {}\n";
        let b = "# note\nservices:\n  un:\n    environment:\n      PORT: 80\n    networks:\n      local:\n      n:\n    expose:\n      - 8080\n    image: \"x:1\"\nnetworks:\n  n:\n";
        assert_eq!(ecarts(a, b), []);
        let c = "services:\n  un:\n    image: x:2\n    expose: [\"8080\", \"8081\"]\n    environment: [PORT=81]\n    networks: [n]\n    read_only: true\nnetworks:\n  n: {}\n";
        let e = |p: &str, k, a: &str, b: &str| (p.to_string(), k, a.to_string(), b.to_string());
        assert_eq!(
            ecarts(a, c),
            [
                e("services un image", "changed", "x:1", "x:2"),
                e("services un expose", "changed", "", "8081"),
                e("services un environment PORT", "changed", "80", "81"),
                e("services un networks local", "removed", "", ""),
                e("services un read_only", "added", "", "true"),
            ]
        );
        let ordre = |l: &str| format!("services:\n  un:\n    command: [{l}]\n");
        assert_eq!(
            ecarts(&ordre("a, b"), &ordre("b, a"))[0],
            e("services un command", "changed", "a|b", "b|a")
        );
    }

    #[test]
    fn une_valeur_ecrite_dans_coolify_reste_cachee() {
        let a = "services:\n  un:\n    environment:\n      CLE: s3cret\n      AUTRE: s3cret\n      REF: ${REF}\n";
        for b in [
            "services:\n  un:\n    environment:\n      CLE: ${CLE:?x}\n",
            "services:\n  un:\n    env_file: .env\n",
            "services:\n  deux:\n    env_file: .env\n",
        ] {
            let l = format!("{:?}", ecarts(a, b));
            assert!(!l.contains("s3cret") && l.contains("${REF}"), "{l}");
        }
    }

    #[test]
    fn ce_qui_disparait_et_ce_qui_manque() {
        let v = |t| lire(t).unwrap();
        let a = v("services:\n  un: {}\nvolumes:\n  d:\nnetworks:\n  n:\n  local:\n");
        let b = v("services:\n  deux: {}\nvolumes:\n  d:\nnetworks:\n  n:\n");
        assert_eq!(perdus(&a, &b), ["service un", "réseau local"]);
        let variable = |nom: &str, valeur: Option<&str>| Variable {
            uuid: String::new(),
            nom: nom.into(),
            valeur: valeur.map(str::to_string),
            verrouillee: valeur.is_none(),
            changee: None,
        };
        let posees = [
            variable("A", Some("x")),
            variable("B", None),
            variable("C", Some("")),
        ];
        let compose = "${A:?a} ${B:?b} ${C:?c} ${D?d} ${D:?d} ${E:-e} ${F}";
        assert_eq!(manquantes(compose, posees.iter()), ["C", "D"]);
    }

    #[test]
    fn les_composes_du_depot_se_lisent() {
        for famille in ["applis", "medias", "socle"] {
            let dossier = format!("{}/../../deploy/{famille}", env!("CARGO_MANIFEST_DIR"));
            for f in std::fs::read_dir(dossier).unwrap().flatten() {
                if f.path().extension().is_some_and(|e| e == "yml") {
                    let t = std::fs::read_to_string(f.path()).unwrap();
                    assert!(lire(&t).is_some(), "{:?}", f.path());
                }
            }
        }
    }
}
