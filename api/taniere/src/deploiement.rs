use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant},
};

use axum::{body::Bytes, extract::State, http::StatusCode, response::Response};
use commun::taniere::Admin;
use futures_util::future::join_all;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    coolify::{Coolify, Genre, Ressource},
    entree::Entrant,
    etat::AppState,
    http::{bd, corps, erreur, invalide, ok, sans_contenu},
    variables,
};

pub struct Delais {
    pub sante: Duration,
    pub sondages: u32,
    pub sans_changement: Duration,
    pub demarrage: Duration,
}

impl Default for Delais {
    fn default() -> Self {
        Self {
            sante: Duration::from_secs(1),
            sondages: 3,
            sans_changement: Duration::from_secs(120),
            demarrage: Duration::from_secs(300),
        }
    }
}

const STABLES: u32 = 3;
const HISTORIQUE: i64 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Etat {
    Attente,
    EnCours,
    AConfirmer,
    Ok,
    Echec,
    Arrete,
    NonLance,
}

impl Etat {
    fn fini(self) -> bool {
        matches!(self, Etat::Ok | Etat::Echec | Etat::Arrete | Etat::NonLance)
    }
}

#[derive(Clone, Debug)]
pub struct Tache {
    uuid: String,
    nom: String,
    genre: Genre,
    etape: usize,
    etat: Etat,
    message: Option<String>,
    sante: Option<String>,
    repond: Option<bool>,
    lancee: Option<Instant>,
    changee: Option<Instant>,
    finie: Option<Instant>,
    stables: u32,
    deploiement: Option<String>,
}

impl Tache {
    fn new(r: Ressource, etape: usize) -> Self {
        Self {
            uuid: r.uuid,
            nom: r.nom,
            genre: r.genre,
            etape,
            etat: Etat::Attente,
            message: None,
            sante: None,
            repond: None,
            lancee: None,
            changee: None,
            finie: None,
            stables: 0,
            deploiement: None,
        }
    }

    fn finir(&mut self, etat: Etat, message: impl Into<Option<String>>) {
        self.etat = etat;
        self.message = message.into();
        self.finie = Some(Instant::now());
    }

    fn json(&self) -> Value {
        let secondes = self
            .lancee
            .map(|d| self.finie.unwrap_or_else(Instant::now).duration_since(d))
            .map(|d| d.as_secs());
        json!({
            "uuid": self.uuid,
            "name": nom_court(&self.nom),
            "step": self.etape,
            "state": self.etat,
            "message": self.message,
            "seconds": secondes,
        })
    }
}

pub struct Livraison {
    id: i64,
    taches: Vec<Tache>,
    arret: bool,
    debut: Instant,
    fin: Option<Instant>,
    derniere_image: bool,
    alerte: Option<String>,
}

pub fn nom_court(nom: &str) -> String {
    let n = nom.to_lowercase();
    let n = n
        .strip_prefix("plbls")
        .and_then(|r| r.strip_prefix(['-', '_', '.', ' ']))
        .unwrap_or(&n);
    let n = n.strip_suffix("-api").unwrap_or(n);
    if n == "auth-gateway" { "security" } else { n }.to_string()
}

fn page_sante(nom: &str, api: &str, web: &str) -> Option<String> {
    let court = nom_court(nom);
    if court == "web" {
        return Some(format!("{web}/healthz"));
    }
    court
        .bytes()
        .all(|b| b.is_ascii_lowercase())
        .then(|| format!("{api}/{court}/healthz"))
}

fn en_marche(statut: &str) -> bool {
    statut.starts_with("running") && !statut.contains("unhealthy") && !statut.contains("starting")
}

fn observer(t: &mut Tache, statut: &str, maintenant: Instant, delais: &Delais) {
    let marche = en_marche(statut);
    if !marche || t.repond == Some(false) {
        t.stables = 0;
        if !statut.is_empty() && !marche {
            t.changee.get_or_insert(maintenant);
        }
    } else if t.changee.is_some() {
        t.stables += 1;
    }
    let depuis = |d: Option<Instant>| d.map_or(Duration::ZERO, |d| maintenant.duration_since(d));
    if t.changee.is_none() {
        if depuis(t.lancee) >= delais.sans_changement {
            t.etat = Etat::AConfirmer;
        }
    } else if t.stables >= STABLES {
        t.finir(Etat::Ok, None);
    } else if depuis(t.changee) >= delais.demarrage {
        let minutes = delais.demarrage.as_secs() / 60;
        t.finir(Etat::Echec, format!("Pas démarré après {minutes} minutes."));
    } else {
        t.etat = Etat::EnCours;
    }
}

async fn code_sante(state: &AppState, url: &str) -> Option<u16> {
    let r = state
        .http()
        .get(url)
        .timeout(Duration::from_secs(4))
        .header("cache-control", "no-cache")
        .send()
        .await
        .ok()?;
    Some(r.status().as_u16())
}

fn modifier<T>(state: &AppState, f: impl FnOnce(&mut Livraison) -> T) -> Option<T> {
    state.livraison().lock().unwrap().as_mut().map(f)
}

fn modifier_tache(state: &AppState, i: usize, f: impl FnOnce(&mut Tache)) {
    modifier(state, |l| f(&mut l.taches[i]));
}

fn copie(state: &AppState, i: usize) -> Option<Tache> {
    modifier(state, |l| l.taches[i].clone())
}

fn arretee(state: &AppState) -> bool {
    modifier(state, |l| l.arret).unwrap_or(true)
}

async fn demarrer(state: &AppState, coolify: &Coolify, i: usize) {
    let Some(t) = copie(state, i) else { return };
    modifier_tache(state, i, |t| t.etat = Etat::EnCours);
    let cfg = state.config();
    let mut sante = page_sante(&t.nom, &cfg.api_url, &cfg.plbls_url);
    if let Some(u) = &sante
        && code_sante(state, u).await != Some(200)
    {
        sante = None;
    }
    if arretee(state) {
        return;
    }
    modifier_tache(state, i, |t| {
        t.lancee = Some(Instant::now());
        t.sante = sante;
    });
    let derniere_image = modifier(state, |l| l.derniere_image).unwrap_or(true);
    match coolify.lancer(&t.uuid, t.genre, derniere_image).await {
        Ok(d) => {
            modifier_tache(state, i, |t| t.deploiement = d);
            if let Err(e) = variables::prises(state.pool(), &nom_court(&t.nom)).await {
                tracing::warn!("variables en attente non mises à jour : {e}");
            }
        }
        Err(m) => modifier_tache(state, i, |t| t.finir(Etat::Echec, m)),
    }
}

async fn sonder_sante(state: &AppState, i: usize) {
    let Some(url) = copie(state, i).and_then(|t| t.sante) else {
        return;
    };
    let code = code_sante(state, &url).await;
    modifier_tache(state, i, |t| {
        t.repond = Some(code == Some(200));
        if code.is_some_and(|c| c != 200) {
            t.changee.get_or_insert_with(Instant::now);
        }
    });
}

async fn suivre(state: &AppState, coolify: &Coolify, i: usize, statut: &str) -> Result<(), String> {
    let Some(t) = copie(state, i) else {
        return Ok(());
    };
    if let Some(d) = &t.deploiement {
        let s = coolify.deploiement(d).await?;
        if s.contains("failed") || s.contains("cancelled") {
            modifier_tache(state, i, |t| {
                t.finir(
                    Etat::Echec,
                    "Le déploiement a échoué dans Coolify.".to_string(),
                );
            });
        }
        if s != "finished" {
            return Ok(());
        }
        modifier_tache(state, i, |t| {
            t.deploiement = None;
            t.changee = Some(Instant::now());
        });
    }
    modifier_tache(state, i, |t| {
        if !t.etat.fini() {
            observer(t, statut, Instant::now(), state.delais());
        }
    });
    Ok(())
}

async fn jouer_etape(state: &AppState, coolify: &Coolify, etape: usize) {
    let indices = |garder: &dyn Fn(&Tache) -> bool| -> Vec<usize> {
        modifier(state, |l| {
            (0..l.taches.len())
                .filter(|&i| l.taches[i].etape == etape && garder(&l.taches[i]))
                .collect()
        })
        .unwrap_or_default()
    };
    join_all(
        indices(&|_| true)
            .iter()
            .map(|&i| demarrer(state, coolify, i)),
    )
    .await;
    let mut tour = 0;
    loop {
        let actives = indices(&|t| !t.etat.fini());
        if actives.is_empty() {
            return;
        }
        if arretee(state) {
            for i in actives {
                modifier_tache(state, i, |t| {
                    if t.lancee.is_some() {
                        t.finir(
                            Etat::Arrete,
                            "Suivi arrêté, Coolify continue de son côté.".to_string(),
                        );
                    } else {
                        t.finir(Etat::NonLance, None);
                    }
                });
            }
            return;
        }
        tokio::time::sleep(state.delais().sante).await;
        join_all(actives.iter().map(|&i| sonder_sante(state, i))).await;
        tour += 1;
        if tour % state.delais().sondages != 0 {
            continue;
        }
        let alerte = match coolify.lister().await {
            Err(e) => Some(e),
            Ok(liste) => {
                let statuts: HashMap<&str, &str> = liste
                    .iter()
                    .map(|r| (r.uuid.as_str(), r.statut.as_str()))
                    .collect();
                join_all(actives.iter().map(|&i| {
                    let uuid = copie(state, i).map(|t| t.uuid).unwrap_or_default();
                    let statut = statuts.get(uuid.as_str()).copied().unwrap_or_default();
                    suivre(state, coolify, i, statut)
                }))
                .await
                .into_iter()
                .find_map(Result::err)
            }
        };
        modifier(state, |l| {
            l.alerte = alerte.map(|e| format!("{e} Nouvel essai en cours."));
        });
    }
}

pub fn est_taniere(nom: &str) -> bool {
    nom_court(nom) == "taniere"
}

async fn annoncer_son_depart(state: &AppState, etape: usize) {
    let depart = modifier(state, |l| {
        let elle = |t: &Tache| t.etape == etape && est_taniere(&t.nom);
        l.taches.iter().any(elle).then(|| {
            let taches: Vec<Value> = l
                .taches
                .iter()
                .map(|t| {
                    let mut v = t.json();
                    if elle(t) {
                        v["state"] = json!(Etat::EnCours);
                        v["left_at"] = json!(l.debut.elapsed().as_secs());
                    }
                    v
                })
                .collect();
            (l.id, json!(taches))
        })
    })
    .flatten();
    let Some((id, taches)) = depart else { return };
    let r = sqlx::query("UPDATE deploiements SET resultat = $2 WHERE id = $1")
        .bind(id)
        .bind(taches)
        .execute(state.pool())
        .await;
    if let Err(e) = r {
        tracing::warn!("redémarrage de Tanière non annoncé : {e}");
    }
}

#[derive(Deserialize)]
struct Gardee {
    uuid: String,
    name: String,
    step: usize,
    state: Etat,
    message: Option<String>,
    seconds: Option<u64>,
    left_at: Option<u64>,
}

pub async fn reprendre(state: &AppState) -> sqlx::Result<()> {
    let ligne: Option<(i64, Option<Value>, bool, i64)> = sqlx::query_as(
        "SELECT id, resultat, fini_a IS NOT NULL, extract(epoch FROM now() - lance_a)::bigint FROM deploiements ORDER BY id DESC LIMIT 1",
    )
    .fetch_optional(state.pool())
    .await?;
    let Some((id, Some(resultat), false, total)) = ligne else {
        return Ok(());
    };
    let total = total.max(0).cast_unsigned();
    let fin = Instant::now();
    let il_y_a = |s: u64| fin.checked_sub(Duration::from_secs(s));
    let gardees: Vec<Gardee> = serde_json::from_value(resultat).unwrap_or_default();
    let taches: Vec<Tache> = gardees
        .into_iter()
        .map(|g| {
            let etat = if est_taniere(&g.name) {
                Etat::Ok
            } else {
                g.state
            };
            let ressource = Ressource {
                uuid: g.uuid,
                nom: g.name,
                genre: Genre::Service,
                statut: String::new(),
                compose: None,
            };
            let mut t = Tache::new(ressource, g.step);
            t.etat = etat;
            t.message = g.message;
            let secondes = g.left_at.map(|d| total.saturating_sub(d)).or(g.seconds);
            t.lancee = secondes.and_then(il_y_a);
            t.finie = Some(fin);
            t
        })
        .collect();
    let bilan: Vec<Value> = taches.iter().map(Tache::json).collect();
    sqlx::query("UPDATE deploiements SET fini_a = now(), resultat = $2 WHERE id = $1")
        .bind(id)
        .bind(json!(bilan))
        .execute(state.pool())
        .await?;
    *state.livraison().lock().unwrap() = Some(Livraison {
        id,
        taches,
        arret: false,
        debut: il_y_a(total).unwrap_or(fin),
        fin: Some(fin),
        derniere_image: false,
        alerte: None,
    });
    Ok(())
}

fn taniere_en_dernier(taches: &mut [Tache]) {
    let autres: Vec<usize> = {
        let mut e: Vec<usize> = taches
            .iter()
            .filter(|t| !est_taniere(&t.nom))
            .map(|t| t.etape)
            .collect();
        e.sort_unstable();
        e.dedup();
        e
    };
    for t in taches.iter_mut() {
        t.etape = if est_taniere(&t.nom) {
            autres.len() + 1
        } else {
            autres.partition_point(|e| *e <= t.etape)
        };
    }
    taches.sort_by_key(|t| t.etape);
}

async fn jouer(state: AppState) {
    let Some(coolify) = state.coolify() else {
        return;
    };
    let etapes = modifier(&state, |l| l.taches.iter().map(|t| t.etape).max())
        .flatten()
        .unwrap_or_default();
    for etape in 1..=etapes {
        annoncer_son_depart(&state, etape).await;
        jouer_etape(&state, coolify, etape).await;
        let suite = modifier(&state, |l| {
            !l.arret
                && l.taches
                    .iter()
                    .all(|t| t.etape != etape || t.etat == Etat::Ok)
        });
        if suite != Some(true) {
            break;
        }
    }
    let bilan = modifier(&state, |l| {
        for t in &mut l.taches {
            if t.etat == Etat::Attente {
                t.finir(Etat::NonLance, None);
            }
        }
        l.fin = Some(Instant::now());
        l.alerte = None;
        let taches: Vec<Value> = l.taches.iter().map(Tache::json).collect();
        (l.id, json!(taches))
    });
    let Some((id, resultat)) = bilan else { return };
    let r = sqlx::query("UPDATE deploiements SET fini_a = now(), resultat = $2 WHERE id = $1")
        .bind(id)
        .bind(resultat)
        .execute(state.pool())
        .await;
    if let Err(e) = r {
        tracing::warn!("bilan du déploiement non enregistré : {e}");
    }
}

pub fn indisponible(message: &str) -> Response {
    erreur(StatusCode::BAD_GATEWAY, "coolify", message)
}

pub fn sans_coolify() -> Response {
    erreur(
        StatusCode::SERVICE_UNAVAILABLE,
        "coolify_absent",
        "TANIERE_COOLIFY_URL et COOLIFY_TOKEN ne sont pas réglés",
    )
}

pub async fn services(State(state): State<AppState>) -> Result<Response, Response> {
    let coolify = state.coolify().ok_or_else(sans_coolify)?;
    let ordre: Option<Value> = sqlx::query_scalar(
        "SELECT etapes FROM deploiements WHERE NOT partiel ORDER BY id DESC LIMIT 1",
    )
    .fetch_optional(state.pool())
    .await
    .map_err(bd)?;
    let services: Vec<Value> = coolify
        .lister()
        .await
        .map_err(|e| indisponible(&e))?
        .iter()
        .map(|r| {
            json!({
                "uuid": r.uuid,
                "kind": r.genre,
                "name": nom_court(&r.nom),
                "running": en_marche(&r.statut),
                "status": r.statut,
            })
        })
        .collect();
    Ok(ok(&json!({ "services": services, "order": ordre })))
}

pub async fn lire(State(state): State<AppState>) -> Response {
    let l = state.livraison().lock().unwrap();
    ok(&match l.as_ref() {
        None => json!({ "current": null }),
        Some(l) => json!({ "current": {
            "finished": l.fin.is_some(),
            "seconds": l.fin.unwrap_or_else(Instant::now).duration_since(l.debut).as_secs(),
            "stopping": l.arret,
            "warning": l.alerte,
            "tasks": l.taches.iter().map(Tache::json).collect::<Vec<_>>(),
        }}),
    })
}

#[derive(Serialize, sqlx::FromRow)]
struct Ancien {
    id: i64,
    #[sqlx(rename = "lance_a")]
    started_at: chrono::DateTime<chrono::Utc>,
    #[sqlx(rename = "fini_a")]
    finished_at: Option<chrono::DateTime<chrono::Utc>>,
    #[sqlx(rename = "par")]
    by: String,
    #[sqlx(rename = "resultat")]
    tasks: Option<Value>,
}

pub async fn historique(State(state): State<AppState>) -> Result<Response, Response> {
    let lignes: Vec<Ancien> = sqlx::query_as(
        "SELECT id, lance_a, fini_a, par, resultat FROM deploiements ORDER BY id DESC LIMIT $1",
    )
    .bind(HISTORIQUE)
    .fetch_all(state.pool())
    .await
    .map_err(bd)?;
    Ok(ok(&lignes))
}

#[derive(Deserialize)]
struct Demande {
    steps: Vec<Vec<String>>,
}

pub async fn lancer(
    State(state): State<AppState>,
    Entrant(admin): Entrant,
    octets: Bytes,
) -> Result<Response, Response> {
    let coolify = state.coolify().ok_or_else(sans_coolify)?;
    let mut d: Demande = corps(&octets, "étapes attendues")?;
    d.steps.retain(|e| !e.is_empty());
    if d.steps.is_empty() {
        return Err(invalide("aucun service choisi"));
    }
    let mut connus: HashMap<String, Ressource> = coolify
        .lister()
        .await
        .map_err(|e| indisponible(&e))?
        .into_iter()
        .map(|r| (r.uuid.clone(), r))
        .collect();
    let mut vus = HashSet::new();
    let mut taches = Vec::new();
    for (i, etape) in d.steps.iter().enumerate() {
        for uuid in etape {
            if !vus.insert(uuid.clone()) {
                return Err(invalide("un service est présent deux fois"));
            }
            let Some(r) = connus.remove(uuid) else {
                return Err(invalide(
                    "un service choisi n'existe plus dans Coolify : recharge la page",
                ));
            };
            taches.push(Tache::new(r, i + 1));
        }
    }
    partir(&state, &admin, taches, false).await?;
    Ok(sans_contenu())
}

pub fn deja() -> Response {
    erreur(
        StatusCode::CONFLICT,
        "running",
        "un déploiement est déjà en cours",
    )
}

pub fn en_cours(state: &AppState) -> bool {
    modifier(state, |l| l.fin.is_none()).unwrap_or(false)
}

pub async fn relancer(
    state: &AppState,
    admin: &Admin,
    ressources: Vec<Ressource>,
) -> Result<(), Response> {
    let ordre: Option<Value> = sqlx::query_scalar(
        "SELECT etapes FROM deploiements WHERE NOT partiel ORDER BY id DESC LIMIT 1",
    )
    .fetch_optional(state.pool())
    .await
    .map_err(bd)?;
    let ordre: Vec<Vec<String>> = ordre
        .and_then(|o| serde_json::from_value(o).ok())
        .unwrap_or_default();
    partir(state, admin, ranger(ressources, &ordre), true).await
}

fn ranger(ressources: Vec<Ressource>, ordre: &[Vec<String>]) -> Vec<Tache> {
    let rang = |r: &Ressource| {
        ordre
            .iter()
            .position(|e| e.contains(&r.uuid))
            .unwrap_or(ordre.len())
    };
    let mut rangs: Vec<usize> = ressources.iter().map(rang).collect();
    rangs.sort_unstable();
    rangs.dedup();
    ressources
        .into_iter()
        .map(|r| {
            let etape = rangs.partition_point(|x| *x <= rang(&r));
            Tache::new(r, etape)
        })
        .collect()
}

async fn partir(
    state: &AppState,
    admin: &Admin,
    mut taches: Vec<Tache>,
    partiel: bool,
) -> Result<(), Response> {
    taniere_en_dernier(&mut taches);
    let mut etapes: Vec<Vec<String>> = Vec::new();
    for t in &taches {
        etapes.resize(etapes.len().max(t.etape), Vec::new());
        etapes[t.etape - 1].push(t.uuid.clone());
    }
    {
        let mut l = state.livraison().lock().unwrap();
        if l.as_ref().is_some_and(|l| l.fin.is_none()) {
            return Err(deja());
        }
        *l = Some(Livraison {
            id: 0,
            taches,
            arret: false,
            debut: Instant::now(),
            fin: None,
            derniere_image: !partiel,
            alerte: None,
        });
    }
    let id: Result<i64, _> = sqlx::query_scalar(
        "INSERT INTO deploiements (par, etapes, partiel) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(&admin.nom)
    .bind(json!(etapes))
    .bind(partiel)
    .fetch_one(state.pool())
    .await;
    let id = match id {
        Ok(id) => id,
        Err(e) => {
            *state.livraison().lock().unwrap() = None;
            return Err(bd(e));
        }
    };
    modifier(state, |l| l.id = id);
    tracing::info!(par = %admin.sub, etapes = %json!(etapes), "déploiement lancé");
    tokio::spawn(jouer(state.clone()));
    Ok(())
}

#[derive(Deserialize)]
struct Confirmation {
    uuid: String,
}

pub async fn confirmer(State(state): State<AppState>, octets: Bytes) -> Result<Response, Response> {
    let c: Confirmation = corps(&octets, "service attendu")?;
    modifier(&state, |l| {
        if let Some(t) = l
            .taches
            .iter_mut()
            .find(|t| t.uuid == c.uuid && t.etat == Etat::AConfirmer)
        {
            t.finir(Etat::Ok, "Confirmé à la main.".to_string());
        }
    });
    Ok(sans_contenu())
}

pub async fn arreter(State(state): State<AppState>) -> Response {
    modifier(&state, |l| l.arret = true);
    sans_contenu()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ressource(uuid: &str) -> Ressource {
        Ressource {
            uuid: uuid.into(),
            nom: "plbls-aegis".into(),
            genre: Genre::Service,
            statut: String::new(),
            compose: None,
        }
    }

    fn tache(lancee: Instant) -> Tache {
        let mut t = Tache::new(ressource("u"), 1);
        t.lancee = Some(lancee);
        t.etat = Etat::EnCours;
        t
    }

    #[test]
    fn noms_et_pages_de_sante() {
        assert_eq!(nom_court("plbls-auth-gateway"), "security");
        assert_eq!(nom_court("Plbls entracte-api"), "entracte");
        assert_eq!(nom_court("taniere"), "taniere");
        let page = |n| page_sante(n, "https://a", "https://w");
        assert_eq!(page("plbls_web").as_deref(), Some("https://w/healthz"));
        assert_eq!(page("vigie").as_deref(), Some("https://a/vigie/healthz"));
        assert_eq!(page("live kit"), None);
    }

    #[test]
    fn un_redemarrage_partiel_garde_l_ordre_habituel() {
        let ordre = [
            vec!["a".into(), "b".into()],
            vec!["c".into()],
            vec!["d".into()],
        ];
        let t = ranger(["nouveau", "d", "b", "a"].map(ressource).to_vec(), &ordre);
        let etapes: Vec<_> = t.iter().map(|t| (t.uuid.as_str(), t.etape)).collect();
        assert_eq!(etapes, [("nouveau", 3), ("d", 2), ("b", 1), ("a", 1)]);
    }

    #[test]
    fn taniere_part_seule_et_en_dernier() {
        let mut t: Vec<Tache> = [("taniere", 1), ("aegis", 2), ("web", 3)]
            .map(|(n, e)| {
                let mut r = ressource(n);
                r.nom = format!("plbls-{n}");
                Tache::new(r, e)
            })
            .to_vec();
        taniere_en_dernier(&mut t);
        let etapes: Vec<_> = t.iter().map(|t| (t.uuid.as_str(), t.etape)).collect();
        assert_eq!(etapes, [("aegis", 1), ("web", 2), ("taniere", 3)]);
    }

    #[test]
    fn un_service_est_pret_apres_un_changement_puis_trois_releves_stables() {
        let (d, t0) = (Delais::default(), Instant::now());
        let mut t = tache(t0);
        observer(&mut t, "running:healthy", t0, &d);
        assert_eq!((t.etat, t.stables), (Etat::EnCours, 0));
        observer(&mut t, "restarting", t0, &d);
        for attendu in [Etat::EnCours, Etat::EnCours, Etat::Ok] {
            observer(&mut t, "running:healthy", t0, &d);
            assert_eq!(t.etat, attendu);
        }
    }

    #[test]
    fn sante_en_panne_remet_les_releves_a_zero() {
        let (d, t0) = (Delais::default(), Instant::now());
        let mut t = tache(t0);
        t.changee = Some(t0);
        observer(&mut t, "running:healthy", t0, &d);
        t.repond = Some(false);
        observer(&mut t, "running:healthy", t0, &d);
        assert_eq!((t.etat, t.stables), (Etat::EnCours, 0));
        observer(&mut t, "running:unhealthy", t0 + d.demarrage, &d);
        assert_eq!(t.etat, Etat::Echec);
        assert!(t.message.unwrap().contains("5 minutes"));
    }

    #[test]
    fn sans_changement_vu_la_personne_confirme() {
        let (d, t0) = (Delais::default(), Instant::now());
        let mut t = tache(t0);
        observer(&mut t, "running:healthy", t0 + d.sans_changement, &d);
        assert_eq!(t.etat, Etat::AConfirmer);
    }
}
