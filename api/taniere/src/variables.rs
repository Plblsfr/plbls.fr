use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::LazyLock,
};

use axum::{
    body::Bytes,
    extract::{Path, State},
    http::StatusCode,
    response::Response,
};
use futures_util::{StreamExt, TryStreamExt, stream};
use regex::Regex;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::{
    coolify::{Coolify, Ressource, Variable},
    deploiement::{self, indisponible, nom_court, sans_coolify},
    depot::{Depot, Reference},
    entree::Entrant,
    etat::AppState,
    http::{bd, corps, erreur, introuvable, invalide, ok, sans_contenu},
};

const VALEUR_MAX: usize = 64 * 1024;
const ENSEMBLE: usize = 6;

static NOM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^[A-Z][A-Z0-9_]{0,99}$").expect("motif"));

fn reservee(nom: &str) -> bool {
    ["COOLIFY_", "SERVICE_"].iter().any(|p| nom.starts_with(p))
}

struct Pose {
    ressource: Ressource,
    variables: HashMap<String, Variable>,
}

type Poses = BTreeMap<String, Pose>;

async fn poses(coolify: &Coolify) -> Result<Poses, Response> {
    let liste = coolify.lister().await.map_err(|e| indisponible(&e))?;
    let lues: Vec<Pose> = stream::iter(liste)
        .map(|ressource| async {
            let variables = coolify.variables(&ressource).await?;
            Ok::<_, String>(Pose {
                ressource,
                variables: variables.into_iter().map(|v| (v.nom.clone(), v)).collect(),
            })
        })
        .buffered(ENSEMBLE)
        .try_collect()
        .await
        .map_err(|e| indisponible(&e))?;
    let mut poses = Poses::new();
    for p in lues {
        poses.entry(nom_court(&p.ressource.nom)).or_insert(p);
    }
    Ok(poses)
}

fn effective<'a>(
    nom: &str,
    pose: Option<&'a Pose>,
    reference: &'a Reference,
) -> (Option<&'a str>, bool) {
    if let Some(v) = pose
        .and_then(|p| p.variables.get(nom))
        .and_then(|v| v.valeur.as_deref())
        .filter(|v| !v.is_empty())
    {
        return (Some(v), true);
    }
    let exigee = pose
        .and_then(|p| p.ressource.compose.as_deref())
        .is_some_and(|c| c.contains(&format!("${{{nom}:?")));
    let depot = reference.valeurs.get(nom).filter(|v| !v.is_empty());
    (depot.filter(|_| !exigee).map(String::as_str), false)
}

fn comparable(valeur: &str, secret: bool) -> bool {
    secret
        || valeur.chars().count() >= 8
            && !valeur
                .chars()
                .all(|c| c.is_ascii_digit() || c == '.' || c == ',')
}

fn dans_un_coffre(valeur: &str) -> bool {
    valeur.contains("{{")
}

fn vue(
    nom: &str,
    poses: &Poses,
    reference: &Reference,
    rangs: &mut HashMap<String, usize>,
) -> Value {
    let fiche = reference.fiches.get(nom);
    let secret = fiche.is_none_or(|f| f.secret);
    let mut services: BTreeSet<&str> = fiche
        .into_iter()
        .flat_map(|f| f.services.iter().map(String::as_str))
        .collect();
    services.extend(
        poses
            .iter()
            .filter(|(_, p)| {
                p.variables
                    .get(nom)
                    .is_some_and(|v| v.verrouillee || v.valeur.as_deref() != Some(""))
            })
            .map(|(s, _)| s.as_str()),
    );
    let mut valeurs = BTreeSet::new();
    let mut verrouillee = false;
    let mut vide = false;
    let mut coolify = false;
    let mut depuis = None;
    let places: Vec<Value> = services
        .iter()
        .map(|s| {
            let pose = poses.get(*s);
            let posee = pose.and_then(|p| p.variables.get(nom));
            let fermee = posee.is_some_and(|v| v.verrouillee);
            let (valeur, ici) = effective(nom, pose, reference);
            verrouillee |= fermee;
            coolify |= ici || fermee;
            if !fermee {
                match valeur {
                    Some(v) => {
                        valeurs.insert(v);
                    }
                    None => vide = true,
                }
            }
            if let Some(d) = posee.filter(|_| ici || fermee).and_then(|v| v.changee) {
                depuis = Some(depuis.map_or(d, |a: chrono::DateTime<chrono::Utc>| a.min(d)));
            }
            json!({
                "service": s,
                "in_coolify": ici || fermee,
                "deployed": pose.is_some(),
                "filled": fermee || valeur.is_some(),
                "locked": fermee,
                "value": valeur.filter(|v| !secret || dans_un_coffre(v)),
            })
        })
        .collect();
    let unique = (valeurs.len() == 1 && !verrouillee)
        .then(|| valeurs.first().copied())
        .flatten();
    let coffre = valeurs.iter().any(|v| dans_un_coffre(v));
    let egale = unique
        .filter(|v| comparable(v, secret) && !dans_un_coffre(v))
        .map(|v| {
            let suivant = rangs.len();
            *rangs.entry(v.to_string()).or_insert(suivant)
        });
    json!({
        "name": nom,
        "role": fiche.map(|f| &f.role),
        "known": fiche.is_some(),
        "secret": secret,
        "optional": fiche.is_none_or(|f| f.facultative),
        "external": fiche.is_some_and(|f| f.externe),
        "loss": fiche.and_then(|f| f.perte.as_ref()),
        "note": fiche.and_then(|f| f.si_changee.as_ref()),
        "advised_days": fiche.and_then(|f| f.rotation_jours),
        "filled": !vide && !services.is_empty(),
        "differs": valeurs.len() > 1,
        "locked": verrouillee,
        "vault": coffre,
        "in_coolify": coolify,
        "changed_at": depuis,
        "value": unique.filter(|v| !secret || dans_un_coffre(v)),
        "same": egale,
        "places": places,
    })
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Groupe {
    names: Vec<String>,
    shared: bool,
    #[serde(default)]
    name: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Site {
    name: String,
    url: String,
    keys: Vec<String>,
}

fn valide_rotations(l: &BTreeMap<String, u32>) -> bool {
    l.iter().all(|(n, j)| NOM.is_match(n) && *j <= 3650)
}

fn valide_groupes(l: &[Groupe]) -> bool {
    l.iter().all(|g| {
        g.names.len() > 1
            && g.names.iter().all(|n| NOM.is_match(n))
            && (g.name.is_empty() || NOM.is_match(&g.name))
    })
}

fn valide_sites(l: &[Site]) -> bool {
    l.iter().all(|s| {
        (1..=60).contains(&s.name.trim().chars().count())
            && s.url.len() <= 500
            && reqwest::Url::parse(&s.url)
                .is_ok_and(|u| u.scheme() == "https" && u.username().is_empty())
            && s.keys.iter().all(|n| NOM.is_match(n))
    })
}

fn relire<T: DeserializeOwned + Serialize>(
    octets: &[u8],
    valide: impl Fn(&T) -> bool,
) -> Result<Value, Response> {
    let refus = "réglage invalide";
    let lu: T = corps(octets, refus)?;
    if !valide(&lu) {
        return Err(invalide(refus));
    }
    Ok(json!(lu))
}

pub async fn regler(
    State(state): State<AppState>,
    Path(cle): Path<String>,
    octets: Bytes,
) -> Result<Response, Response> {
    let valeur = match cle.as_str() {
        "rotations" => relire(&octets, valide_rotations)?,
        "groups" => relire(&octets, |l: &Vec<Groupe>| valide_groupes(l))?,
        "sites" => relire(&octets, |l: &Vec<Site>| valide_sites(l))?,
        _ => return Err(introuvable()),
    };
    sqlx::query(
        "INSERT INTO variables_reglages (cle, valeur) VALUES ($1, $2)
         ON CONFLICT (cle) DO UPDATE SET valeur = EXCLUDED.valeur",
    )
    .bind(&cle)
    .bind(valeur)
    .execute(state.pool())
    .await
    .map_err(bd)?;
    Ok(sans_contenu())
}

pub async fn prises(pool: &PgPool, service: &str) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM variables_en_attente WHERE service = $1")
        .bind(service)
        .execute(pool)
        .await?;
    Ok(())
}

async fn retenir(state: &AppState, service: &str) -> Result<(), Response> {
    sqlx::query("INSERT INTO variables_en_attente (service) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(service)
        .execute(state.pool())
        .await
        .map_err(bd)?;
    Ok(())
}

async fn en_attente(state: &AppState, poses: &Poses) -> Result<Vec<String>, Response> {
    let mut l: Vec<String> =
        sqlx::query_scalar("SELECT service FROM variables_en_attente ORDER BY service")
            .fetch_all(state.pool())
            .await
            .map_err(bd)?;
    l.retain(|s| poses.contains_key(s));
    Ok(l)
}

pub async fn oublier(State(state): State<AppState>) -> Result<Response, Response> {
    sqlx::query("DELETE FROM variables_en_attente")
        .execute(state.pool())
        .await
        .map_err(bd)?;
    Ok(sans_contenu())
}

fn sans_depot() -> Response {
    erreur(
        StatusCode::SERVICE_UNAVAILABLE,
        "depot_absent",
        "TANIERE_DEPOT_TOKEN n'est pas réglé",
    )
}

fn acces(state: &AppState) -> Result<(&Coolify, &Depot), Response> {
    Ok((
        state.coolify().ok_or_else(sans_coolify)?,
        state.depot().ok_or_else(sans_depot)?,
    ))
}

async fn tout(state: &AppState) -> Result<(Poses, Reference), Response> {
    let (coolify, depot) = acces(state)?;
    let reference = async {
        depot
            .lire()
            .await
            .map_err(|e| erreur(StatusCode::BAD_GATEWAY, "depot", &e))
    };
    tokio::try_join!(poses(coolify), reference)
}

pub async fn lister(State(state): State<AppState>) -> Result<Response, Response> {
    let (poses, reference) = tout(&state).await?;
    let reglages: Vec<(String, Value)> =
        sqlx::query_as("SELECT cle, valeur FROM variables_reglages")
            .fetch_all(state.pool())
            .await
            .map_err(bd)?;
    let reglage = |cle: &str, vide: Value| {
        reglages
            .iter()
            .find(|(c, _)| c == cle)
            .map_or(vide, |(_, v)| v.clone())
    };
    let noms: BTreeSet<&str> = reference
        .fiches
        .keys()
        .chain(poses.values().flat_map(|p| p.variables.keys()))
        .map(String::as_str)
        .filter(|n| !reservee(n))
        .collect();
    let mut rangs = HashMap::new();
    let variables: Vec<Value> = noms
        .iter()
        .map(|n| vue(n, &poses, &reference, &mut rangs))
        .collect();
    let services: BTreeSet<&str> = poses
        .keys()
        .chain(reference.fiches.values().flat_map(|f| &f.services))
        .map(String::as_str)
        .collect();
    Ok(ok(&json!({
        "services": services.iter().map(|s| json!({
            "name": s,
            "deployed": poses.contains_key(*s),
        })).collect::<Vec<_>>(),
        "variables": variables,
        "pending": en_attente(&state, &poses).await?,
        "rotations": reglage("rotations", json!({})),
        "groups": reglage("groups", json!([])),
        "sites": reglage("sites", json!([])),
    })))
}

#[derive(Deserialize)]
struct Demandee {
    name: String,
    service: Option<String>,
}

pub async fn reveler(
    State(state): State<AppState>,
    Entrant(admin): Entrant,
    octets: Bytes,
) -> Result<Response, Response> {
    let d: Demandee = corps(&octets, "variable attendue")?;
    let (poses, reference) = tout(&state).await?;
    let valeur = match &d.service {
        Some(s) => effective(&d.name, poses.get(s), &reference).0,
        None => poses
            .values()
            .find_map(|p| Some(effective(&d.name, Some(p), &reference)).filter(|(_, ici)| *ici))
            .and_then(|(v, _)| v)
            .or_else(|| effective(&d.name, None, &reference).0),
    }
    .ok_or_else(introuvable)?;
    tracing::info!(par = %admin.sub, variable = %d.name, "valeur affichée");
    Ok(ok(&json!({ "value": valeur })))
}

#[derive(Deserialize)]
struct Changement {
    name: String,
    value: Option<String>,
    #[serde(default)]
    to: Vec<String>,
    #[serde(default)]
    remove: Vec<String>,
}

#[derive(Deserialize)]
struct Demande {
    changes: Vec<Changement>,
    #[serde(default)]
    save_only: bool,
}

struct Ecritures {
    poser: BTreeMap<String, BTreeMap<String, String>>,
    retirer: Vec<(String, String, String)>,
}

fn preparer(
    changements: &[Changement],
    poses: &Poses,
    reference: &Reference,
) -> Result<Ecritures, String> {
    let mut e = Ecritures {
        poser: BTreeMap::new(),
        retirer: Vec::new(),
    };
    let mut noms = BTreeSet::new();
    for c in changements {
        if !NOM.is_match(&c.name) || reservee(&c.name) {
            return Err(format!("« {} » n'est pas un nom accepté.", c.name));
        }
        if !noms.insert(&c.name) {
            return Err(format!("{} est présente deux fois.", c.name));
        }
        if c.value
            .as_ref()
            .is_some_and(|v| v.len() > VALEUR_MAX || v.contains('\0'))
        {
            return Err(format!("La valeur de {} est refusée.", c.name));
        }
        if let Some(s) = c.to.iter().find(|s| c.remove.contains(s)) {
            return Err(format!("{} est à la fois donnée et retirée à {s}.", c.name));
        }
        let valeur = match &c.value {
            Some(v) => v.clone(),
            None if c.to.is_empty() => String::new(),
            None => {
                let mut connues: BTreeSet<&str> = poses
                    .values()
                    .map(|p| effective(&c.name, Some(p), reference))
                    .filter(|(_, ici)| *ici)
                    .filter_map(|(v, _)| v)
                    .collect();
                if connues.is_empty() {
                    connues.extend(effective(&c.name, None, reference).0);
                }
                match (connues.len(), connues.first()) {
                    (1, Some(v)) => v.to_string(),
                    (0, _) => return Err(format!("{} n'a pas de valeur à recopier.", c.name)),
                    _ => return Err(format!("{} a plusieurs valeurs : choisis-en une.", c.name)),
                }
            }
        };
        for s in &c.to {
            if !poses.contains_key(s) {
                return Err(format!("{s} n'existe pas dans Coolify."));
            }
            e.poser
                .entry(s.clone())
                .or_default()
                .insert(c.name.clone(), valeur.clone());
        }
        for s in &c.remove {
            if let Some(v) = poses.get(s).and_then(|p| p.variables.get(&c.name)) {
                e.retirer.push((s.clone(), c.name.clone(), v.uuid.clone()));
            }
        }
    }
    Ok(e)
}

pub async fn appliquer(
    State(state): State<AppState>,
    Entrant(admin): Entrant,
    octets: Bytes,
) -> Result<Response, Response> {
    let d: Demande = corps(&octets, "changements attendus")?;
    if !d.save_only && deploiement::en_cours(&state) {
        return Err(deploiement::deja());
    }
    let (coolify, _) = acces(&state)?;
    let (poses, reference) = tout(&state).await?;
    let e = preparer(&d.changes, &poses, &reference).map_err(|m| invalide(&m))?;
    let mut faits: BTreeSet<&str> = BTreeSet::new();
    let echec = |faits: &BTreeSet<&str>, s: &str, m: &str| {
        let deja = if faits.is_empty() {
            "Rien n'a été changé avant.".to_string()
        } else {
            let l: Vec<&str> = faits.iter().copied().collect();
            format!("Déjà enregistré dans {}.", l.join(", "))
        };
        indisponible(&format!(
            "{s} n'a pas été enregistré : {m} {deja} Aucun service n'a été redémarré."
        ))
    };
    for (s, valeurs) in &e.poser {
        let r = coolify.ecrire(&poses[s].ressource, valeurs).await;
        r.map_err(|m| echec(&faits, s, &m))?;
        let noms: Vec<&String> = valeurs.keys().collect();
        tracing::info!(par = %admin.sub, service = %s, variables = ?noms, "variables enregistrées");
        retenir(&state, s).await?;
        faits.insert(s);
    }
    for (s, nom, uuid) in &e.retirer {
        let r = coolify.retirer(&poses[s].ressource, uuid).await;
        r.map_err(|m| echec(&faits, s, &m))?;
        tracing::info!(par = %admin.sub, service = %s, variable = %nom, "variable retirée");
        retenir(&state, s).await?;
        faits.insert(s);
    }
    let attendent = en_attente(&state, &poses).await?;
    if attendent.is_empty() {
        return Err(invalide("aucun changement"));
    }
    let relances: Vec<Ressource> = attendent
        .iter()
        .filter(|_| !d.save_only)
        .map(|s| poses[s].ressource.clone())
        .collect();
    let noms: Vec<String> = relances.iter().map(|r| nom_court(&r.nom)).collect();
    if !relances.is_empty() {
        deploiement::relancer(&state, &admin, relances).await?;
    }
    Ok(ok(&json!({ "restarting": noms })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coolify::Genre;

    fn reference() -> Reference {
        Reference {
            fiches: toml::from_str(
                "[A_TOKEN]\nrole = \"R\"\nservices = [\"un\", \"deux\"]\nsecret = true\n\
                 [B_PORT]\nrole = \"R\"\nservices = [\"un\"]\n\
                 [C_CLE]\nrole = \"R\"\nservices = [\"deux\"]\nsecret = true\n",
            )
            .unwrap(),
            valeurs: commun::env::lire_fichier("B_PORT=8080"),
        }
    }

    fn poses(l: &[(&str, &[(&str, &str)])]) -> Poses {
        l.iter()
            .map(|(s, vars)| {
                let pose = Pose {
                    ressource: Ressource {
                        uuid: format!("u-{s}"),
                        nom: s.to_string(),
                        genre: Genre::Service,
                        statut: String::new(),
                        compose: (*s == "exige")
                            .then(|| "environment:\n  X: ${B_PORT:?absent}".into()),
                    },
                    variables: vars
                        .iter()
                        .map(|(n, v)| {
                            let v = Variable {
                                uuid: format!("{s}-{n}"),
                                nom: n.to_string(),
                                valeur: Some(v.to_string()),
                                verrouillee: false,
                                changee: None,
                            };
                            (n.to_string(), v)
                        })
                        .collect(),
                };
                (s.to_string(), pose)
            })
            .collect()
    }

    fn changement(nom: &str, valeur: Option<&str>, to: &[&str], remove: &[&str]) -> Changement {
        let l = |l: &[&str]| l.iter().map(|s| s.to_string()).collect();
        Changement {
            name: nom.into(),
            value: valeur.map(str::to_string),
            to: l(to),
            remove: l(remove),
        }
    }

    #[test]
    fn un_secret_ne_sort_jamais_de_la_liste() {
        let p = poses(&[
            ("un", &[("A_TOKEN", "s3cret")]),
            ("deux", &[("A_TOKEN", "s3cret"), ("C_CLE", "s3cret")]),
        ]);
        let r = reference();
        let mut rangs = HashMap::new();
        let a = vue("A_TOKEN", &p, &r, &mut rangs);
        let c = vue("C_CLE", &p, &r, &mut rangs);
        assert!(!format!("{a}{c}").contains("s3cret"));
        assert_eq!((&a["filled"], &a["differs"]), (&json!(true), &json!(false)));
        assert_eq!(a["same"], c["same"]);
        let inconnue = poses(&[("un", &[("Z", "s3cret")])]);
        let z = vue("Z", &inconnue, &r, &mut rangs);
        assert_eq!((&z["known"], &z["value"]), (&json!(false), &Value::Null));
    }

    #[test]
    fn valeurs_du_depot_vides_et_differentes() {
        let r = reference();
        let mut rangs = HashMap::new();
        let p = poses(&[
            ("un", &[("A_TOKEN", "x"), ("B_PORT", "")]),
            ("deux", &[("A_TOKEN", "y")]),
        ]);
        let b = vue("B_PORT", &p, &r, &mut rangs);
        assert_eq!(
            (&b["value"], &b["in_coolify"], &b["same"]),
            (&json!("8080"), &json!(false), &Value::Null)
        );
        assert_eq!(vue("A_TOKEN", &p, &r, &mut rangs)["differs"], json!(true));
        assert_eq!(vue("C_CLE", &p, &r, &mut rangs)["filled"], json!(false));
        let exige = poses(&[("exige", &[("B_PORT", "")])]);
        assert_eq!(effective("B_PORT", exige.get("exige"), &r), (None, false));
        let coffre = poses(&[("deux", &[("C_CLE", "${{vault.a:C}}")])]);
        let c = vue("C_CLE", &coffre, &r, &mut rangs);
        assert_eq!(
            (&c["vault"], &c["value"]),
            (&json!(true), &json!("${{vault.a:C}}"))
        );
    }

    #[test]
    fn preparer_recopie_ou_refuse() {
        let r = reference();
        let p = poses(&[
            ("un", &[("A_TOKEN", "x")]),
            ("deux", &[]),
            ("trois", &[("A_TOKEN", "x")]),
        ]);
        let ok = |c| preparer(&[c], &p, &r);
        let e = ok(changement("A_TOKEN", None, &["deux"], &["trois"]))
            .ok()
            .unwrap();
        assert_eq!(e.poser["deux"]["A_TOKEN"], "x");
        assert_eq!(
            e.retirer,
            [("trois".into(), "A_TOKEN".into(), "trois-A_TOKEN".into())]
        );
        assert_eq!(
            ok(changement("B_PORT", None, &["deux"], &[]))
                .ok()
                .unwrap()
                .poser["deux"]["B_PORT"],
            "8080"
        );
        for (c, attendu) in [
            (changement("a b", Some("x"), &["un"], &[]), "nom accepté"),
            (
                changement("COOLIFY_URL", Some("x"), &["un"], &[]),
                "nom accepté",
            ),
            (changement("N", Some("x"), &["nulle"], &[]), "n'existe pas"),
            (changement("N", None, &["un"], &[]), "pas de valeur"),
            (changement("N", Some("x"), &["un"], &["un"]), "à la fois"),
        ] {
            assert!(ok(c).err().unwrap().contains(attendu));
        }
        let q = poses(&[("un", &[("A_TOKEN", "x")]), ("deux", &[("A_TOKEN", "y")])]);
        let c = changement("A_TOKEN", None, &["un"], &[]);
        assert!(
            preparer(&[c], &q, &r)
                .err()
                .unwrap()
                .contains("plusieurs valeurs")
        );
    }
}
