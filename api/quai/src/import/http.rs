use std::collections::{BTreeMap, BTreeSet};

use axum::{body::Bytes, extract::State};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{
    compose::{self, Import, Parametres, Remarque, Ressource, ServiceCompose},
    traefik,
    variables::{self, Attribution, Entrees},
};
use crate::{
    adoption::Genre,
    coffre::{
        self,
        http::{Brouillon, coffre},
        modele::{COMMUN, Etat, Valeur},
        operations::Operation,
    },
    etat::AppState,
    garde::Personne,
    http::{Erreur, Reponse, lire_json, ok},
    journal,
    moteur::{Conteneur, Labels, est_gere},
    proxy::route,
    services::{Definition, EtatVoulu, Service},
};

const TEXTE_MAX: usize = 1024 * 1024;
const LABEL_PROJET: &str = "com.docker.compose.project";
const LABEL_SERVICE: &str = "com.docker.compose.service";

fn vrai() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Demande {
    compose: String,
    #[serde(default)]
    project: Option<String>,
    #[serde(default)]
    env: Option<String>,
    #[serde(default = "vrai")]
    from_containers: bool,
    #[serde(default)]
    prefix: String,
    #[serde(default)]
    decisions: Decisions,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Decisions {
    #[serde(default)]
    services: BTreeMap<String, Choix>,
    #[serde(default)]
    variables: BTreeMap<String, String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Choix {
    Create,
    Update,
    Skip,
}

struct ServicePrevu {
    compose: ServiceCompose,
    statut: &'static str,
    existant: Option<Service>,
    proposee: Option<Definition>,
    defaut: Choix,
    ecarts: Vec<Value>,
    conteneur: Option<Conteneur>,
}

struct RoutePrevue {
    definition: route::Definition,
    source: &'static str,
    routeur: String,
    statut: &'static str,
    existante: Option<route::Route>,
}

struct Analyse {
    projet: String,
    prefixe: String,
    import: Import,
    services: Vec<ServicePrevu>,
    routes: Vec<RoutePrevue>,
    attribution: Attribution,
    env: coffre::import::Analyse,
    reseaux_docker: Option<BTreeSet<String>>,
    volumes_docker: Option<BTreeSet<String>>,
    apres: Etat,
    docker: bool,
}

fn remarque(service: Option<&str>, champ: &str, message: impl Into<String>) -> Remarque {
    Remarque {
        service: service.map(str::to_string),
        field: Some(champ.into()),
        message: message.into(),
    }
}

fn ecarts(actuelle: &Definition, proposee: &Definition) -> Vec<Value> {
    let a = serde_json::to_value(actuelle).unwrap_or_default();
    let p = serde_json::to_value(proposee).unwrap_or_default();
    let (Some(a), Some(p)) = (a.as_object(), p.as_object()) else {
        return vec![];
    };
    let champs: BTreeSet<&String> = a.keys().chain(p.keys()).collect();
    champs
        .into_iter()
        .filter(|k| a.get(*k) != p.get(*k))
        .map(|k| json!({ "field": k, "current": a.get(k), "proposed": p.get(k) }))
        .collect()
}

fn choisir_conteneur(cs: Vec<&Conteneur>) -> Option<Conteneur> {
    cs.into_iter()
        .max_by_key(|c| (c.etat.tourne(), c.cree))
        .cloned()
}

async fn analyser(state: &AppState, p: &Personne, d: &Demande) -> Result<Analyse, Erreur> {
    let cle = coffre(state)?;
    if d.compose.len() > TEXTE_MAX || d.env.as_ref().is_some_and(|e| e.len() > TEXTE_MAX) {
        return Err(Erreur::invalide("compose et env : 1 Mio au plus chacun"));
    }
    let brut = compose::lire_yaml(&d.compose).map_err(Erreur::invalide)?;
    let projet = d
        .project
        .clone()
        .or_else(|| brut.nom.clone())
        .ok_or_else(|| Erreur::invalide("project : absent du compose (name:), à donner"))?;
    if !compose::projet_valide(&projet) {
        return Err(Erreur::invalide(format!(
            "project : nom de projet Compose attendu (a-z, 0-9, « - », « _ ») ({projet})"
        )));
    }
    if !compose::prefixe_valide(&d.prefix) {
        return Err(Erreur::invalide(
            "prefix : a-z, 0-9 et « - », 24 caractères au plus",
        ));
    }
    let env = coffre::import::analyser(d.env.as_deref().unwrap_or_default());
    let colle: BTreeMap<String, Valeur> = env
        .lignes
        .iter()
        .map(|l| (l.cle.clone(), l.valeur.clone()))
        .collect();
    let m = state.moteur();
    let mut avertissements = vec![];
    let tous = match m.conteneurs().await {
        Ok(c) => Some(c),
        Err(e) => {
            tracing::warn!("import : Docker : {e}");
            avertissements.push(remarque(
                None,
                "docker",
                "Docker injoignable : conteneurs, réseaux et volumes existants non vérifiés",
            ));
            None
        }
    };
    let services_compose = brut.services();
    let mut du_projet: BTreeMap<String, Conteneur> = BTreeMap::new();
    for s in &services_compose {
        let cs: Vec<&Conteneur> = tous
            .iter()
            .flatten()
            .filter(|c| {
                !c.gere()
                    && c.labels.get(LABEL_PROJET) == Some(&projet)
                    && c.labels.get(LABEL_SERVICE) == Some(s)
            })
            .collect();
        if let Some(c) = choisir_conteneur(cs) {
            du_projet.insert(s.clone(), c);
        }
    }
    let mut envs: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    if d.from_containers {
        for (s, c) in &du_projet {
            match m.inspecter(&c.id).await {
                Ok(det) => {
                    envs.insert(s.clone(), det.env.0.clone());
                }
                Err(e) => avertissements.push(remarque(
                    Some(s),
                    "container",
                    format!("conteneur {} illisible : {e}", c.nom),
                )),
            }
        }
    }
    let mut valeurs = variables::valeurs_interpolation(&colle, &envs);
    let mut import = compose::convertir(
        &brut,
        &Parametres {
            projet: &projet,
            prefixe: &d.prefix,
            valeurs: &valeurs,
            secret: &variables::est_secret,
        },
    );
    for v in valeurs.values_mut() {
        zeroize::Zeroize::zeroize(v);
    }
    import.avertissements.splice(0..0, avertissements);
    let existants: BTreeMap<String, Service> = crate::services::depot::lister(state.base())
        .await?
        .into_iter()
        .map(|s| (s.nom.clone(), s))
        .collect();
    let mut services = vec![];
    for s in std::mem::take(&mut import.services) {
        let existant = existants.get(&s.nom).cloned();
        let mut proposee = s.definition.clone();
        if let (Some(p), Some(e)) = (&mut proposee, &existant) {
            p.delai_drainage_s = e.definition.delai_drainage_s;
            for v in &mut p.volumes {
                v.partage = e
                    .definition
                    .volumes
                    .iter()
                    .any(|x| x.partage && x.source == v.source && x.cible == v.cible);
            }
            if p.ports.is_empty() && p.volume_non_partageable().is_none() {
                p.strategie = e.definition.strategie;
            }
        }
        let statut = match (&proposee, &existant) {
            _ if !s.erreurs.is_empty() => "error",
            (_, None) => "new",
            (Some(p), Some(e)) if p == &e.definition => "same",
            _ => "different",
        };
        let ecarts = match (&proposee, &existant) {
            (Some(p), Some(e)) if statut == "different" => ecarts(&e.definition, p),
            _ => vec![],
        };
        let conteneur = du_projet.get(&s.nom_compose).cloned();
        if let (Some(c), Some(p)) = (&conteneur, &proposee) {
            let r = p.reference();
            if c.image != r && !c.image.starts_with(&format!("{r}@")) {
                import.notes.push(remarque(
                    Some(&s.nom_compose),
                    "image",
                    format!(
                        "le conteneur {} tourne sur {}, la définition donne {r}",
                        c.nom, c.image
                    ),
                ));
            }
        }
        services.push(ServicePrevu {
            defaut: if statut == "new" {
                Choix::Create
            } else {
                Choix::Skip
            },
            compose: s,
            statut,
            existant,
            proposee,
            ecarts,
            conteneur,
        });
    }
    let mut routes: Vec<RoutePrevue> = vec![];
    let existantes = route::lister(state.base()).await?;
    for sp in &services {
        let vides = Labels::new();
        let sources = [
            (&sp.compose.labels, "compose"),
            (
                sp.conteneur.as_ref().map_or(&vides, |c| &c.labels),
                "container",
            ),
        ];
        for (labels, source) in sources {
            let (regles, avs) = traefik::routes(labels);
            for a in avs {
                import
                    .avertissements
                    .push(remarque(Some(&sp.compose.nom_compose), "labels", a));
            }
            for r in regles {
                if let Some(deja) = routes.iter().find(|x| {
                    x.definition.domaine == r.domaine && x.definition.prefixe == r.prefixe
                }) {
                    if deja.definition.service != sp.compose.nom || deja.definition.port != r.port {
                        import.avertissements.push(remarque(
                            Some(&sp.compose.nom_compose),
                            "labels",
                            format!(
                                "{}{} déjà routé vers {}:{} : route ignorée",
                                r.domaine, r.prefixe, deja.definition.service, deja.definition.port
                            ),
                        ));
                    }
                    continue;
                }
                let definition = route::Definition {
                    domaine: r.domaine,
                    prefixe: r.prefixe,
                    service: sp.compose.nom.clone(),
                    port: r.port,
                    options: route::Options::default(),
                };
                let existante = existantes
                    .iter()
                    .find(|x| {
                        x.definition.domaine == definition.domaine
                            && x.definition.prefixe == definition.prefixe
                    })
                    .cloned();
                let statut = match &existante {
                    None => "new",
                    Some(x)
                        if x.definition.service == definition.service
                            && x.definition.port == definition.port =>
                    {
                        "same"
                    }
                    Some(_) => "conflict",
                };
                routes.push(RoutePrevue {
                    definition,
                    source,
                    routeur: r.routeur,
                    statut,
                    existante,
                });
            }
        }
    }
    let (reseaux_docker, volumes_docker) = if tous.is_some() {
        (
            m.reseaux()
                .await
                .ok()
                .map(|r| r.into_iter().map(|x| x.nom).collect()),
            m.volumes()
                .await
                .ok()
                .map(|v| v.into_iter().map(|x| x.nom).collect()),
        )
    } else {
        (None, None)
    };
    let mut c = state.base().acquire().await?;
    let b = Brouillon::charger(&mut c, cle, p.sub()).await?;
    let compose_services: Vec<ServiceCompose> =
        services.iter().map(|s| s.compose.clone()).collect();
    let attribution = variables::attribuer(&Entrees {
        services: &compose_services,
        resolues: &import.resolues,
        colle: &colle,
        conteneurs: &envs,
        etat: b.apres(),
        avant: &b.avant,
    });
    for env in envs.values_mut() {
        for (_, v) in env.iter_mut() {
            zeroize::Zeroize::zeroize(v);
        }
    }
    Ok(Analyse {
        projet,
        prefixe: d.prefix.clone(),
        import,
        services,
        routes,
        attribution,
        env,
        reseaux_docker,
        volumes_docker,
        apres: b.apres().clone(),
        docker: tous.is_some(),
    })
}

fn existe(r: &Ressource, docker: &Option<BTreeSet<String>>) -> Value {
    let mut v = serde_json::to_value(r).unwrap_or_default();
    v["exists"] = json!(docker.as_ref().map(|d| d.contains(&r.docker_name)));
    v
}

fn recus(a: &Analyse, nom: &str) -> Value {
    let mut propres: BTreeSet<&str> = BTreeSet::new();
    let mut heritees: BTreeSet<&str> = BTreeSet::new();
    for v in &a.attribution.variables {
        if v.default_decision == nom {
            propres.insert(&v.key);
        } else if v.default_decision == COMMUN
            && (v.readers.iter().any(|r| r == nom)
                || (v.readers.is_empty() && v.candidates.iter().any(|r| r == nom)))
        {
            heritees.insert(&v.key);
        }
    }
    let mut total: BTreeSet<&str> = a.apres.effectif(nom).into_keys().collect();
    total.extend(propres.iter().copied());
    total.extend(heritees.iter().copied());
    json!({ "own": propres, "inherited": heritees, "receives": total })
}

fn rapport(a: &Analyse) -> Value {
    let compte = |liste: &mut dyn Iterator<Item = &'static str>| {
        let mut m: BTreeMap<&str, usize> = BTreeMap::new();
        for s in liste {
            *m.entry(s).or_default() += 1;
        }
        json!(m)
    };
    let mut notes = a.import.notes.clone();
    let env_file: Vec<&str> = a
        .services
        .iter()
        .filter(|s| s.compose.env_file)
        .map(|s| s.compose.nom.as_str())
        .collect();
    if !env_file.is_empty() {
        notes.push(Remarque {
            service: None,
            field: Some("env_file".into()),
            message: format!(
                "env_file: .env donnait tout le .env ({} clés collées) à {} ; avec Quai, un service ne reçoit que ses entrées et les clés communes qu'il hérite (services[].variables.receives)",
                a.env.lignes.len(),
                env_file.join(", ")
            ),
        });
    }
    for (s, cles) in &a.attribution.inconnues {
        notes.push(remarque(
            Some(s),
            "container",
            format!(
                "variables du conteneur sans rapport avec le compose ni les catalogues, non importées (ENV de l'image ?) : {}",
                cles.join(", ")
            ),
        ));
    }
    json!({
        "project": a.projet,
        "prefix": a.prefixe,
        "docker_available": a.docker,
        "summary": {
            "services": compte(&mut a.services.iter().map(|s| s.statut)),
            "routes": compte(&mut a.routes.iter().map(|r| r.statut)),
            "variables": compte(&mut a.attribution.variables.iter().map(|v| v.status)),
        },
        "services": a.services.iter().map(|s| json!({
            "name": s.compose.nom,
            "compose_service": s.compose.nom_compose,
            "status": s.statut,
            "errors": s.compose.erreurs,
            "default_decision": s.defaut,
            "differences": s.ecarts,
            "definition": s.proposee,
            "env_file": s.compose.env_file,
            "container": s.conteneur.as_ref().map(|c| json!({"id": c.id, "name": c.nom, "state": c.etat, "image": c.image})),
            "variables": recus(a, &s.compose.nom),
            "desired_state": s.existant.as_ref().map_or(EtatVoulu::Arrete, |e| e.etat_voulu),
        })).collect::<Vec<_>>(),
        "routes": a.routes.iter().map(|r| {
            let mut v = json!({
                "domain": r.definition.domaine,
                "path_prefix": r.definition.prefixe,
                "service": r.definition.service,
                "port": r.definition.port,
                "source": r.source,
                "router": r.routeur,
                "status": r.statut,
            });
            if let Some(x) = r.existante.as_ref().filter(|_| r.statut == "conflict") {
                v["existing"] = json!({"id": x.id, "service": x.definition.service, "port": x.definition.port});
            }
            v
        }).collect::<Vec<_>>(),
        "networks": a.import.reseaux.iter().map(|r| existe(r, &a.reseaux_docker)).collect::<Vec<_>>(),
        "volumes": a.import.volumes.iter().map(|r| existe(r, &a.volumes_docker)).collect::<Vec<_>>(),
        "variables": a.attribution.variables,
        "warnings": a.import.avertissements,
        "notes": notes,
        "env": { "errors": a.env.erreurs, "warnings": a.env.avertissements, "ignored_lines": a.env.ignorees },
    })
}

pub async fn apercu(State(state): State<AppState>, p: Personne, corps: Bytes) -> Reponse {
    let d = lire_json::<Demande>(&corps)?;
    let a = analyser(&state, &p, &d).await?;
    Ok(ok(&rapport(&a)))
}

struct Plan {
    creer: Vec<(String, Definition)>,
    modifier: Vec<(String, Definition)>,
    ignores: Vec<String>,
    routes: Vec<route::Definition>,
    conflits: Vec<Value>,
    ops: Vec<Operation>,
    cles: Vec<Value>,
    variables_ignorees: Vec<Value>,
}

fn planifier(a: &Analyse, d: &Decisions) -> Result<Plan, Erreur> {
    if let Some(e) = a.env.erreurs.first() {
        return Err(Erreur::invalide(format!(
            "env : ligne {} : {}",
            e.line, e.message
        )));
    }
    if let Some(n) = d
        .services
        .keys()
        .find(|n| !a.services.iter().any(|s| &s.compose.nom == *n))
    {
        return Err(Erreur::invalide(format!(
            "decisions.services : {n} n'est pas un service importé"
        )));
    }
    if let Some(k) = d
        .variables
        .keys()
        .find(|k| !a.attribution.variables.iter().any(|v| &v.key == *k))
    {
        return Err(Erreur::invalide(format!(
            "decisions.variables : {k} n'est pas une variable de l'import"
        )));
    }
    let mut plan = Plan {
        creer: vec![],
        modifier: vec![],
        ignores: vec![],
        routes: vec![],
        conflits: vec![],
        ops: vec![],
        cles: vec![],
        variables_ignorees: vec![],
    };
    let mut disponibles: BTreeSet<String> = a.apres.services.clone();
    for s in &a.services {
        let nom = &s.compose.nom;
        let choix = d.services.get(nom).copied().unwrap_or(s.defaut);
        if choix != Choix::Skip && s.statut == "error" {
            return Err(Erreur::invalide(format!(
                "{nom} : {}",
                s.compose.erreurs.join(" ; ")
            )));
        }
        let proposee = s.proposee.clone();
        match (choix, &s.existant, proposee) {
            (Choix::Skip, _, _) => plan.ignores.push(nom.clone()),
            (Choix::Create, Some(_), _) => {
                return Err(Erreur::conflit(
                    "service_exists",
                    format!("le service {nom} existe déjà : update ou skip"),
                ));
            }
            (Choix::Update, None, _) => {
                return Err(Erreur::introuvable(format!(
                    "service {nom} inconnu : create ou skip"
                )));
            }
            (Choix::Create, None, Some(p)) => {
                disponibles.insert(nom.clone());
                plan.creer.push((nom.clone(), p));
            }
            (Choix::Update, Some(_), Some(p)) => plan.modifier.push((nom.clone(), p)),
            (_, _, None) => return Err(Erreur::invalide(format!("{nom} : définition absente"))),
        }
    }
    for r in &a.routes {
        if !disponibles.contains(&r.definition.service) {
            continue;
        }
        match r.statut {
            "new" => plan.routes.push(r.definition.clone()),
            "conflict" => plan.conflits.push(json!({
                "domain": r.definition.domaine,
                "path_prefix": r.definition.prefixe,
                "service": r.definition.service,
            })),
            _ => {}
        }
    }
    for v in &a.attribution.variables {
        let explicite = d.variables.get(&v.key);
        let choix = explicite
            .cloned()
            .unwrap_or_else(|| v.default_decision.clone());
        if explicite.is_none()
            && choix != "skip"
            && choix != COMMUN
            && !disponibles.contains(&choix)
        {
            plan.variables_ignorees.push(
                json!({"key": v.key, "reason": format!("service {choix} ni existant ni créé")}),
            );
            continue;
        }
        let ops =
            variables::operations(v, &choix, &disponibles, &a.apres).map_err(Erreur::invalide)?;
        if !ops.is_empty() {
            plan.cles.push(json!({"key": v.key, "scope": choix}));
        }
        plan.ops.extend(ops);
    }
    Ok(plan)
}

fn resume_ops(ops: &[Operation]) -> Vec<Value> {
    ops.iter()
        .map(|o| serde_json::to_value(o).unwrap_or_default())
        .collect()
}

async fn adoptables(state: &AppState, a: &Analyse) -> Result<Vec<(Genre, String)>, Erreur> {
    if !a.docker {
        return Ok(vec![]);
    }
    let m = state.moteur();
    let reseaux = m.reseaux().await?;
    let volumes = m.volumes().await?;
    let mut sortie = vec![];
    for r in &a.import.reseaux {
        if reseaux
            .iter()
            .any(|x| x.nom == r.docker_name && !est_gere(&x.labels))
        {
            sortie.push((Genre::Reseau, r.docker_name.clone()));
        }
    }
    for v in &a.import.volumes {
        if volumes
            .iter()
            .any(|x| x.nom == v.docker_name && !est_gere(&x.labels))
        {
            sortie.push((Genre::Volume, v.docker_name.clone()));
        }
    }
    Ok(sortie)
}

pub async fn importer(State(state): State<AppState>, p: Personne, corps: Bytes) -> Reponse {
    let mut cible = "compose:?".to_string();
    let r = async {
        let d = lire_json::<Demande>(&corps)?;
        let a = analyser(&state, &p, &d).await?;
        cible = format!("compose:{}", a.projet);
        let plan = planifier(&a, &d.decisions)?;
        let k = coffre(&state)?;
        let mut noms: Vec<&String> = plan
            .creer
            .iter()
            .chain(plan.modifier.iter())
            .map(|(n, _)| n)
            .collect();
        noms.sort();
        let verrous: Vec<_> = noms.iter().map(|n| state.verrou(n)).collect();
        let mut gardes = vec![];
        for v in &verrous {
            gardes.push(v.lock().await);
        }
        let adoptes = adoptables(&state, &a).await?;
        let mut tx = state.base().begin_with("BEGIN IMMEDIATE").await?;
        for (genre, nom) in &adoptes {
            crate::adoption::adopter_sur(&mut tx, *genre, nom, &p).await?;
        }
        for (n, def) in &plan.creer {
            crate::services::depot::creer_sur(&mut tx, n, def).await?;
        }
        for (n, def) in &plan.modifier {
            crate::services::depot::remplacer_sur(&mut tx, n, def).await?;
        }
        let mut routes = vec![];
        for r in &plan.routes {
            let id = route::creer_sur(&mut tx, r).await?;
            routes.push(json!({"id": id, "domain": r.domaine, "path_prefix": r.prefixe, "service": r.service, "port": r.port}));
        }
        if !plan.ops.is_empty() {
            coffre::depot::ajouter_sur(&mut tx, k, p.sub(), &plan.ops).await?;
        }
        tx.commit().await?;
        drop(gardes);
        let adoptes = json!({
            "networks": adoptes.iter().filter(|(g, _)| *g == Genre::Reseau).map(|(_, n)| n).collect::<Vec<_>>(),
            "volumes": adoptes.iter().filter(|(g, _)| *g == Genre::Volume).map(|(_, n)| n).collect::<Vec<_>>(),
        });
        Ok((a.projet.clone(), plan, routes, adoptes))
    }
    .await;
    let details = match &r {
        Ok((projet, plan, routes, adoptes)) => json!({
            "project": projet,
            "adopted": adoptes,
            "services_created": plan.creer.iter().map(|(n, _)| n).collect::<Vec<_>>(),
            "services_updated": plan.modifier.iter().map(|(n, _)| n).collect::<Vec<_>>(),
            "routes": routes,
            "variables": plan.cles,
            "operations": resume_ops(&plan.ops),
        }),
        Err(_) => json!({}),
    };
    journal::noter(state.base(), &p, "import.compose", &cible, details, &r).await;
    let (projet, plan, routes, adoptes) = r?;
    let proxy_recharge = if routes.is_empty() {
        None
    } else {
        Some(match state.aiguillage().recharger().await {
            Ok(_) => true,
            Err(e) => {
                tracing::warn!("{e} : les routes importées seront lues au prochain rechargement");
                false
            }
        })
    };
    let k = coffre(&state)?;
    let mut c = state.base().acquire().await?;
    let brouillon = Brouillon::charger(&mut c, k, p.sub()).await?.vue();
    Ok(ok(&json!({
        "project": projet,
        "services": {
            "created": plan.creer.iter().map(|(n, _)| n).collect::<Vec<_>>(),
            "updated": plan.modifier.iter().map(|(n, _)| n).collect::<Vec<_>>(),
            "skipped": plan.ignores,
        },
        "routes": { "created": routes, "conflicts": plan.conflits },
        "variables": {
            "operations": plan.ops.len(),
            "keys": plan.cles,
            "skipped": plan.variables_ignorees,
        },
        "adopted": adoptes,
        "draft": brouillon,
        "proxy_reloaded": proxy_recharge,
    })))
}
