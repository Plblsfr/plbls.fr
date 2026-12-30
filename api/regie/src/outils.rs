use std::{
    io::{ErrorKind, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path as Chemin, PathBuf},
    sync::{Arc, RwLock},
};

use axum::{
    body::Bytes,
    extract::{Path, State},
    http::StatusCode,
    response::Response,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    arr::Service,
    config::{Arr, Config, Qbittorrent},
    etat::AppState,
    http::{self, conflit, introuvable, invalide, ok, sans_contenu},
    telechargements::corps,
};

const FICHIER: &str = "outils.json";
const OUTILS_MAX: usize = 60;
const AUTRE: &str = "autre";

pub struct Modele {
    pub genre: &'static str,
    nom: &'static str,
    role: &'static str,
    pub sonde: &'static str,
    pub version: &'static str,
}

const fn modele(
    genre: &'static str,
    nom: &'static str,
    role: &'static str,
    sonde: &'static str,
    version: &'static str,
) -> Modele {
    Modele {
        genre,
        nom,
        role,
        sonde,
        version,
    }
}

const INTEGRES: usize = 6;
const MODELES: [Modele; 15] = [
    modele("prowlarr", "Prowlarr", "Sites de recherche", "", ""),
    modele("radarr", "Radarr", "Films", "", ""),
    modele("sonarr", "Sonarr", "Séries", "", ""),
    modele("lidarr", "Lidarr", "Musique", "", ""),
    modele(
        "qbittorrent",
        "qBittorrent",
        "Téléchargements et partage",
        "",
        "",
    ),
    modele(
        "cross-seed",
        "cross-seed",
        "Partage sur d’autres trackers",
        "/api/status",
        "",
    ),
    modele(
        "bazarr",
        "Bazarr",
        "Sous-titres",
        "/api/system/status",
        "/data/bazarr_version",
    ),
    modele(
        "jellyfin",
        "Jellyfin",
        "Lecture",
        "/System/Info/Public",
        "/Version",
    ),
    modele(
        "jellyseerr",
        "Jellyseerr",
        "Demandes de films et séries",
        "/api/v1/status",
        "/version",
    ),
    modele(
        "readarr",
        "Readarr",
        "Livres",
        "/api/v1/system/status",
        "/version",
    ),
    modele(
        "whisparr",
        "Whisparr",
        "Vidéos",
        "/api/v3/system/status",
        "/version",
    ),
    modele(
        "flaresolverr",
        "FlareSolverr",
        "Aide aux sites de recherche",
        "/",
        "/version",
    ),
    modele(
        "sabnzbd",
        "SABnzbd",
        "Téléchargements Usenet",
        "/api?mode=version&output=json",
        "/version",
    ),
    modele(
        "autobrr",
        "autobrr",
        "Annonces des trackers",
        "/api/healthz/liveness",
        "",
    ),
    modele(
        "tdarr",
        "Tdarr",
        "Conversion des vidéos",
        "/api/v2/status",
        "/version",
    ),
];

pub fn modele_de(genre: &str) -> Option<&'static Modele> {
    MODELES.iter().find(|m| m.genre == genre)
}

fn integre(genre: &str) -> bool {
    MODELES[..INTEGRES].iter().any(|m| m.genre == genre)
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Outil {
    pub id: String,
    pub genre: String,
    pub nom: String,
    pub role: String,
    pub adresse: String,
    pub cle: String,
    pub utilisateur: String,
    pub mot_de_passe: String,
    pub actif: bool,
}

impl Outil {
    fn du_modele(m: &Modele) -> Self {
        Self {
            id: m.genre.into(),
            genre: m.genre.into(),
            nom: m.nom.into(),
            role: m.role.into(),
            actif: true,
            ..Self::default()
        }
    }

    pub fn complet(&self) -> bool {
        !self.adresse.is_empty()
            && (!integre(&self.genre) || self.genre == "qbittorrent" || !self.cle.is_empty())
    }

    fn vue(&self) -> Value {
        json!({
            "id": self.id,
            "kind": self.genre,
            "name": self.nom,
            "role": self.role,
            "address": self.adresse,
            "enabled": self.actif,
            "has_key": !self.cle.is_empty(),
            "user": self.utilisateur,
            "has_password": !self.mot_de_passe.is_empty(),
        })
    }

    fn modifier(&mut self, v: &Value) -> Result<(), String> {
        if self.genre == AUTRE {
            lire(v, "name", 60, &mut self.nom)?;
            lire(v, "role", 80, &mut self.role)?;
            if self.nom.is_empty() {
                return Err("Il manque le nom de l’outil.".into());
            }
        }
        lire(v, "address", 300, &mut self.adresse)?;
        self.adresse = adresse(&self.adresse)?;
        lire(v, "key", 500, &mut self.cle)?;
        if !self.cle.bytes().all(|b| b.is_ascii_graphic()) {
            return Err("La clé contient un espace ou un caractère inattendu.".into());
        }
        lire(v, "user", 200, &mut self.utilisateur)?;
        lire(v, "password", 500, &mut self.mot_de_passe)?;
        match v.get("enabled") {
            None => {}
            Some(Value::Bool(b)) => self.actif = *b,
            Some(_) => return Err("enabled : booléen attendu".into()),
        }
        if self.genre == "qbittorrent" && self.cle.is_empty() && self.mot_de_passe.is_empty() {
            return Err("Il manque la clé d’API, ou le compte et son mot de passe.".into());
        }
        if !self.complet() {
            return Err("Il manque la clé d’API.".into());
        }
        Ok(())
    }
}

fn lire(v: &Value, champ: &str, max: usize, cible: &mut String) -> Result<(), String> {
    match v.get(champ) {
        None | Some(Value::Null) => Ok(()),
        Some(Value::String(t)) => {
            let t = t.trim();
            if t.chars().count() > max || t.chars().any(char::is_control) {
                return Err(format!("{champ} : {max} caractères au plus, sur une ligne"));
            }
            *cible = t.to_string();
            Ok(())
        }
        Some(_) => Err(format!("{champ} : texte attendu")),
    }
}

fn adresse(brute: &str) -> Result<String, String> {
    if brute.is_empty() {
        return Err("Il manque l’adresse.".into());
    }
    let refus = || "L’adresse doit ressembler à http://nom:port.".to_string();
    let url = reqwest::Url::parse(brute).map_err(|_| refus())?;
    let simple = matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none();
    if !simple {
        return Err(refus());
    }
    Ok(brute.trim_end_matches('/').to_string())
}

fn de_la_configuration(cfg: &Config) -> Vec<Outil> {
    let arr = |genre: &str, a: &Option<Arr>| {
        let (a, m) = (a.as_ref()?, modele_de(genre)?);
        Some(Outil {
            adresse: a.url.clone(),
            cle: a.cle.clone(),
            ..Outil::du_modele(m)
        })
    };
    let qbittorrent = cfg
        .qbittorrent
        .as_ref()
        .zip(modele_de("qbittorrent"))
        .map(|(q, m)| Outil {
            adresse: q.url.clone(),
            cle: q.cle.clone().unwrap_or_default(),
            utilisateur: q.utilisateur.clone(),
            mot_de_passe: q.mot_de_passe.clone(),
            ..Outil::du_modele(m)
        });
    [
        arr("prowlarr", &cfg.prowlarr),
        arr("radarr", &cfg.radarr),
        arr("sonarr", &cfg.sonarr),
        arr("lidarr", &cfg.lidarr),
        qbittorrent,
    ]
    .into_iter()
    .flatten()
    .collect()
}

pub struct Registre {
    dossier: PathBuf,
    courant: RwLock<Arc<Vec<Outil>>>,
    ecriture: tokio::sync::Mutex<()>,
}

impl Registre {
    pub fn charger(cfg: &Config) -> Result<Self, String> {
        let fichier = cfg.reglages.join(FICHIER);
        let liste = match std::fs::read(&fichier) {
            Ok(octets) => serde_json::from_slice(&octets)
                .map_err(|e| format!("{} illisible : {e}", fichier.display()))?,
            Err(e) if e.kind() == ErrorKind::NotFound => de_la_configuration(cfg),
            Err(e) => return Err(format!("{} illisible : {e}", fichier.display())),
        };
        Ok(Self {
            dossier: cfg.reglages.clone(),
            courant: RwLock::new(Arc::new(liste)),
            ecriture: tokio::sync::Mutex::default(),
        })
    }

    pub fn liste(&self) -> Arc<Vec<Outil>> {
        self.courant
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    fn actif(&self, genre: &str) -> Option<Outil> {
        self.liste()
            .iter()
            .find(|o| o.genre == genre && o.actif && o.complet())
            .cloned()
    }

    pub fn arr(&self, service: Service) -> Option<Arr> {
        self.acces(service.cle())
    }

    pub fn acces(&self, genre: &str) -> Option<Arr> {
        self.actif(genre).map(|o| Arr {
            url: o.adresse,
            cle: o.cle,
        })
    }

    pub fn qbittorrent(&self) -> Option<Qbittorrent> {
        self.actif("qbittorrent").map(|o| Qbittorrent {
            url: o.adresse,
            cle: (!o.cle.is_empty()).then_some(o.cle),
            utilisateur: o.utilisateur,
            mot_de_passe: o.mot_de_passe,
        })
    }

    async fn changer<T>(
        &self,
        changement: impl FnOnce(&mut Vec<Outil>) -> Result<T, Response>,
    ) -> Result<T, Response> {
        let _garde = self.ecriture.lock().await;
        let mut liste = self.liste().as_ref().clone();
        let rendu = changement(&mut liste)?;
        let (dossier, copie) = (self.dossier.clone(), liste.clone());
        let ecrit = tokio::task::spawn_blocking(move || ecrire(&dossier, &copie))
            .await
            .unwrap_or_else(|e| Err(std::io::Error::other(e)));
        if let Err(e) = ecrit {
            tracing::error!("réglages des outils non enregistrés : {e}");
            return Err(http::erreur(
                StatusCode::INTERNAL_SERVER_ERROR,
                "settings_unwritable",
                "Les réglages ne peuvent pas être enregistrés : le dossier REGIE_REGLAGES de Régie n’est pas accessible en écriture.",
            ));
        }
        *self
            .courant
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Arc::new(liste);
        Ok(rendu)
    }
}

fn ecrire(dossier: &Chemin, liste: &[Outil]) -> std::io::Result<()> {
    let provisoire = dossier.join(format!("{FICHIER}.tmp"));
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&provisoire)?;
    f.write_all(&serde_json::to_vec_pretty(liste)?)?;
    f.sync_all()?;
    std::fs::rename(provisoire, dossier.join(FICHIER))
}

async fn appliquer(state: &AppState, genre: &str) {
    if genre == "qbittorrent" {
        state.session_qbittorrent().oublier().await;
    }
    state.suivi().relire();
}

pub async fn lister(State(state): State<AppState>) -> Response {
    let liste = state.outils().liste();
    let suggestions: Vec<Value> = MODELES
        .iter()
        .filter(|m| !liste.iter().any(|o| o.genre == m.genre))
        .map(|m| {
            json!({
                "kind": m.genre,
                "name": m.nom,
                "role": m.role,
                "address": state.config().adresses.get(m.genre),
            })
        })
        .collect();
    ok(&json!({
        "tools": liste.iter().map(Outil::vue).collect::<Vec<_>>(),
        "suggestions": suggestions,
    }))
}

fn identifiant(liste: &[Outil], genre: &str) -> String {
    let pris = |id: &str| liste.iter().any(|o| o.id == id);
    if genre != AUTRE && !pris(genre) {
        return genre.to_string();
    }
    (1..=liste.len() + 1)
        .map(|n| format!("{genre}-{n}"))
        .find(|id| !pris(id))
        .unwrap_or_else(|| genre.to_string())
}

pub async fn ajouter(State(state): State<AppState>, octets: Bytes) -> Response {
    let v = match corps(&octets) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let mut outil = match v["kind"].as_str() {
        Some(AUTRE) => Outil {
            genre: AUTRE.into(),
            actif: true,
            ..Outil::default()
        },
        Some(g) => match modele_de(g) {
            Some(m) => Outil::du_modele(m),
            None => return invalide("kind : outil inconnu"),
        },
        None => return invalide("kind : texte attendu"),
    };
    if let Err(m) = outil.modifier(&v) {
        return invalide(&m);
    }
    let ajout = state
        .outils()
        .changer(|liste| {
            if liste.len() >= OUTILS_MAX {
                return Err(conflit("too_many", "60 outils au plus"));
            }
            if integre(&outil.genre) && liste.iter().any(|o| o.genre == outil.genre) {
                return Err(conflit(
                    "exists",
                    &format!("{} est déjà dans la liste.", outil.nom),
                ));
            }
            outil.id = identifiant(liste, &outil.genre);
            liste.push(outil.clone());
            Ok(outil)
        })
        .await;
    match ajout {
        Ok(o) => {
            tracing::info!("outil ajouté : {}", o.id);
            appliquer(&state, &o.genre).await;
            http::json(StatusCode::CREATED, &o.vue())
        }
        Err(r) => r,
    }
}

pub async fn modifier(
    State(state): State<AppState>,
    Path(id): Path<String>,
    octets: Bytes,
) -> Response {
    let v = match corps(&octets) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let change = state
        .outils()
        .changer(|liste| {
            let o = liste
                .iter_mut()
                .find(|o| o.id == id)
                .ok_or_else(introuvable)?;
            o.modifier(&v).map_err(|m| invalide(&m))?;
            Ok(o.clone())
        })
        .await;
    match change {
        Ok(o) => {
            tracing::info!("outil modifié : {}", o.id);
            appliquer(&state, &o.genre).await;
            ok(&o.vue())
        }
        Err(r) => r,
    }
}

pub async fn retirer(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    let retrait = state
        .outils()
        .changer(|liste| {
            let i = liste
                .iter()
                .position(|o| o.id == id)
                .ok_or_else(introuvable)?;
            Ok(liste.remove(i))
        })
        .await;
    match retrait {
        Ok(o) => {
            tracing::info!("outil retiré : {}", o.id);
            appliquer(&state, &o.genre).await;
            sans_contenu()
        }
        Err(r) => r,
    }
}

pub async fn secret(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    match state.outils().liste().iter().find(|o| o.id == id) {
        Some(o) => ok(&json!({ "key": o.cle, "password": o.mot_de_passe })),
        None => introuvable(),
    }
}

pub async fn sonder(http: &reqwest::Client, o: &Outil) -> Result<Option<String>, String> {
    let m = modele_de(&o.genre);
    let mut r = http.get(format!("{}{}", o.adresse, m.map_or("", |m| m.sonde)));
    if !o.cle.is_empty() {
        r = r.header("X-Api-Key", &o.cle);
    }
    let rep = r
        .send()
        .await
        .map_err(|e| format!("injoignable ({})", commun::http::cause(&e.without_url())))?;
    match (rep.status().as_u16(), m) {
        (s @ 500.., _) => Err(format!("HTTP {s}")),
        (_, None) => Ok(None),
        (401 | 403, _) => Err("clé d'API refusée".into()),
        (200..=299, Some(m)) if !m.version.is_empty() => Ok(rep
            .json::<Value>()
            .await
            .ok()
            .and_then(|v| v.pointer(m.version)?.as_str().map(String::from))
            .filter(|v| !v.is_empty() && v.len() <= 40)),
        (200..=299, _) => Ok(None),
        (s, _) => Err(format!("HTTP {s}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adresses_acceptees_et_refusees() {
        assert_eq!(
            adresse("http://lidarr:8686/").as_deref(),
            Ok("http://lidarr:8686")
        );
        assert_eq!(
            adresse("https://exemple.fr/sonarr").as_deref(),
            Ok("https://exemple.fr/sonarr")
        );
        for faux in [
            "",
            "lidarr:8686",
            "ftp://nas",
            "file:///etc/passwd",
            "http://moi:secret@nas",
            "http://nas/?a=1",
            "http://nas/#x",
        ] {
            assert!(adresse(faux).is_err(), "{faux}");
        }
    }

    #[test]
    fn identifiants_uniques() {
        let o = |id: &str| Outil {
            id: id.into(),
            ..Outil::default()
        };
        assert_eq!(identifiant(&[], "bazarr"), "bazarr");
        assert_eq!(identifiant(&[o("bazarr")], "bazarr"), "bazarr-1");
        assert_eq!(identifiant(&[o("autre-1")], "autre"), "autre-2");
    }
}
