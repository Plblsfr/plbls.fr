pub mod depot;
pub mod http;
#[cfg(test)]
mod tests;

use std::{net::SocketAddr, time::Duration};

use chrono::{DateTime, Utc};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};

use crate::{
    etat::AppState,
    metriques::{Evenement, GenreEvenement},
};

pub const PERIODE: Duration = Duration::from_secs(5);
pub const INTERVALLE_MIN: i64 = 30;
pub const INTERVALLE_DEFAUT: i64 = 60;
pub const DELAI_DEFAUT: i64 = 10_000;
pub const ECHECS_DEFAUT: i64 = 3;
pub const ATTENDU_DEFAUT: &str = "2xx,3xx";
pub const CORPS_MAX: usize = 1 << 20;
pub const EN_PARALLELE: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Methode {
    #[serde(rename = "GET")]
    Get,
    #[serde(rename = "HEAD")]
    Head,
}

impl Methode {
    pub fn cle(self) -> &'static str {
        match self {
            Methode::Get => "GET",
            Methode::Head => "HEAD",
        }
    }

    pub fn lire(v: &str) -> Option<Self> {
        match v {
            "GET" => Some(Methode::Get),
            "HEAD" => Some(Methode::Head),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum EtatSonde {
    #[serde(rename = "unknown")]
    Inconnu,
    #[serde(rename = "up")]
    Disponible,
    #[serde(rename = "down")]
    EnEchec,
}

impl EtatSonde {
    pub fn cle(self) -> &'static str {
        match self {
            EtatSonde::Inconnu => "unknown",
            EtatSonde::Disponible => "up",
            EtatSonde::EnEchec => "down",
        }
    }

    pub fn lire(v: &str) -> Self {
        match v {
            "up" => EtatSonde::Disponible,
            "down" => EtatSonde::EnEchec,
            _ => EtatSonde::Inconnu,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    pub url: String,
    #[serde(default = "get")]
    pub method: Methode,
    #[serde(default = "attendu")]
    pub expected_status: String,
    #[serde(default = "delai")]
    pub timeout_ms: i64,
    #[serde(default = "intervalle")]
    pub interval_s: i64,
    #[serde(default)]
    pub keyword: Option<String>,
    #[serde(default = "echecs")]
    pub failures_before_down: i64,
    #[serde(default = "vrai")]
    pub enabled: bool,
    #[serde(default)]
    pub service: Option<String>,
}

fn get() -> Methode {
    Methode::Get
}
fn attendu() -> String {
    ATTENDU_DEFAUT.into()
}
fn delai() -> i64 {
    DELAI_DEFAUT
}
fn intervalle() -> i64 {
    INTERVALLE_DEFAUT
}
fn echecs() -> i64 {
    ECHECS_DEFAUT
}
fn vrai() -> bool {
    true
}

impl Definition {
    pub fn pour(url: String, service: Option<String>) -> Self {
        Self {
            url,
            method: Methode::Get,
            expected_status: attendu(),
            timeout_ms: DELAI_DEFAUT,
            interval_s: INTERVALLE_DEFAUT,
            keyword: None,
            failures_before_down: ECHECS_DEFAUT,
            enabled: true,
            service,
        }
    }

    pub fn valider(&mut self) -> Result<(), String> {
        let u = reqwest::Url::parse(&self.url).map_err(|e| format!("url invalide : {e}"))?;
        let hote = u.host_str().unwrap_or_default();
        if u.scheme() != "https" {
            return Err("url : https attendu".into());
        }
        if !crate::proxy::route::domaine_valide(hote)
            || hote.parse::<std::net::IpAddr>().is_ok()
            || hote.ends_with(".localhost")
            || hote.ends_with(".internal")
            || hote.ends_with(".local")
        {
            return Err(format!("url : nom de domaine public attendu ({hote})"));
        }
        if !u.username().is_empty() || u.password().is_some() {
            return Err("url : identifiants interdits".into());
        }
        if u.port().is_some_and(|p| p != 443) {
            return Err("url : port 443 attendu".into());
        }
        if u.fragment().is_some() || self.url.len() > 2048 {
            return Err("url : sans fragment, 2048 caractères au plus".into());
        }
        self.url = u.to_string();
        self.expected_status = Attendu::lire(&self.expected_status)?.texte();
        if !(1000..=30_000).contains(&self.timeout_ms) {
            return Err("timeout_ms : de 1000 à 30000".into());
        }
        if !(INTERVALLE_MIN..=86_400).contains(&self.interval_s) {
            return Err(format!("interval_s : de {INTERVALLE_MIN} à 86400"));
        }
        if self.timeout_ms >= self.interval_s * 1000 {
            return Err("timeout_ms doit rester sous interval_s".into());
        }
        if !(1..=20).contains(&self.failures_before_down) {
            return Err("failures_before_down : de 1 à 20".into());
        }
        if let Some(k) = &self.keyword {
            if k.is_empty() || k.chars().count() > 200 {
                return Err("keyword : de 1 à 200 caractères".into());
            }
            if self.method == Methode::Head {
                return Err("keyword : GET seulement (HEAD n'a pas de corps)".into());
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attendu(Vec<(u16, u16)>);

impl Attendu {
    pub fn lire(v: &str) -> Result<Self, String> {
        let erreur = || {
            format!("expected_status : codes (200) ou plages (2xx) séparés par des virgules ({v})")
        };
        let mut plages = vec![];
        for t in v.split(',').map(str::trim) {
            let plage = match t.strip_suffix("xx") {
                Some(c) => {
                    let c: u16 = c
                        .parse()
                        .ok()
                        .filter(|c| (1..=5).contains(c))
                        .ok_or_else(erreur)?;
                    (c * 100, c * 100 + 99)
                }
                None => {
                    let c: u16 = t
                        .parse()
                        .ok()
                        .filter(|c| (100..=599).contains(c))
                        .ok_or_else(erreur)?;
                    (c, c)
                }
            };
            plages.push(plage);
        }
        if plages.is_empty() || plages.len() > 10 {
            return Err(erreur());
        }
        Ok(Self(plages))
    }

    pub fn accepte(&self, code: u16) -> bool {
        self.0.iter().any(|(a, b)| (*a..=*b).contains(&code))
    }

    pub fn texte(&self) -> String {
        self.0
            .iter()
            .map(|(a, b)| {
                if a == b {
                    a.to_string()
                } else {
                    format!("{}xx", a / 100)
                }
            })
            .collect::<Vec<_>>()
            .join(",")
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Sonde {
    pub id: i64,
    #[serde(flatten)]
    pub definition: Definition,
    #[serde(rename = "status")]
    pub etat: EtatSonde,
    #[serde(rename = "consecutive_failures")]
    pub echecs: i64,
    #[serde(rename = "last_check_at")]
    pub dernier_le: Option<DateTime<Utc>>,
    #[serde(rename = "certificate_expires_at")]
    pub cert_expire: Option<DateTime<Utc>>,
    #[serde(rename = "certificate_days_left")]
    pub cert_jours: Option<i64>,
    #[serde(skip)]
    pub cert_alerte: bool,
    #[serde(rename = "created_at")]
    pub cree_le: String,
    #[serde(rename = "updated_at")]
    pub modifie_le: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Constat {
    pub ok: bool,
    #[serde(rename = "status_code")]
    pub code: Option<u16>,
    #[serde(rename = "duration_ms")]
    pub duree_ms: i64,
    #[serde(rename = "error")]
    pub erreur: Option<String>,
    #[serde(skip)]
    pub cert_expire: Option<i64>,
}

pub struct Sondes {
    client: std::sync::Mutex<reqwest::Client>,
}

impl Default for Sondes {
    fn default() -> Self {
        Self {
            client: std::sync::Mutex::new(client(&[], &[])),
        }
    }
}

impl Sondes {
    pub fn client(&self) -> reqwest::Client {
        self.client.lock().unwrap().clone()
    }

    pub fn remplacer_client(&self, c: reqwest::Client) {
        *self.client.lock().unwrap() = c;
    }
}

pub fn client(racines: &[Vec<u8>], resolutions: &[(&str, SocketAddr)]) -> reqwest::Client {
    let mut b = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(10))
        .user_agent(concat!("quai-sonde/", env!("CARGO_PKG_VERSION")))
        .tls_info(true)
        .dns_resolver(commun::http::resolveur_public());
    for r in racines {
        b = b.add_root_certificate(reqwest::Certificate::from_der(r).expect("certificat racine"));
    }
    for (d, a) in resolutions {
        b = b.resolve(d, *a);
    }
    b.build().expect("client des sondes")
}

fn echeance(r: &reqwest::Response) -> Option<i64> {
    let der = r
        .extensions()
        .get::<reqwest::tls::TlsInfo>()?
        .peer_certificate()?;
    let (_, x509) = x509_parser::parse_x509_certificate(der).ok()?;
    Some(x509.validity().not_after.timestamp())
}

async fn corps_contient(mut r: reqwest::Response, mot: &str) -> Result<bool, reqwest::Error> {
    let mut lu: Vec<u8> = vec![];
    while let Some(m) = r.chunk().await? {
        lu.extend_from_slice(&m);
        if memchr(&lu, mot.as_bytes()) {
            return Ok(true);
        }
        if lu.len() >= CORPS_MAX {
            break;
        }
    }
    Ok(false)
}

fn memchr(meule: &[u8], aiguille: &[u8]) -> bool {
    meule.windows(aiguille.len()).any(|w| w == aiguille)
}

pub async fn sonder(client: &reqwest::Client, d: &Definition) -> Constat {
    let debut = std::time::Instant::now();
    let delai = Duration::from_millis(d.timeout_ms.max(1) as u64);
    let attendu = Attendu::lire(&d.expected_status).unwrap_or_else(|_| Attendu(vec![(200, 399)]));
    let requete = match d.method {
        Methode::Get => client.get(&d.url),
        Methode::Head => client.head(&d.url),
    };
    let duree = |debut: std::time::Instant| debut.elapsed().as_millis() as i64;
    let echec = |e: &reqwest::Error, debut| Constat {
        ok: false,
        code: e.status().map(|s| s.as_u16()),
        duree_ms: duree(debut),
        erreur: Some(if e.is_timeout() {
            format!("délai dépassé ({} ms)", d.timeout_ms)
        } else {
            commun::http::cause(e)
        }),
        cert_expire: None,
    };
    let travail = async {
        let r = requete
            .timeout(delai)
            .send()
            .await
            .map_err(|e| echec(&e, debut))?;
        let code = r.status().as_u16();
        let cert_expire = echeance(&r);
        let mut c = Constat {
            ok: true,
            code: Some(code),
            duree_ms: 0,
            erreur: None,
            cert_expire,
        };
        if !attendu.accepte(code) {
            c.ok = false;
            c.erreur = Some(format!("code {code} inattendu ({})", attendu.texte()));
        } else if let Some(mot) = &d.keyword {
            match corps_contient(r, mot).await {
                Ok(true) => {}
                Ok(false) => {
                    c.ok = false;
                    c.erreur = Some("mot-clé absent de la réponse".into());
                }
                Err(e) => {
                    let mut e = echec(&e, debut);
                    e.code = Some(code);
                    e.cert_expire = cert_expire;
                    return Err(e);
                }
            }
        }
        c.duree_ms = duree(debut);
        Ok(c)
    };
    match tokio::time::timeout(delai + Duration::from_millis(500), travail).await {
        Ok(Ok(c)) | Ok(Err(c)) => c,
        Err(_) => Constat {
            ok: false,
            code: None,
            duree_ms: duree(debut),
            erreur: Some(format!("délai dépassé ({} ms)", d.timeout_ms)),
            cert_expire: None,
        },
    }
}

pub fn transition(
    etat: EtatSonde,
    echecs: i64,
    ok: bool,
    echecs_max: i64,
) -> (EtatSonde, i64, Option<GenreEvenement>) {
    if ok {
        let genre = (etat == EtatSonde::EnEchec).then_some(GenreEvenement::SondeRetablie);
        return (EtatSonde::Disponible, 0, genre);
    }
    let echecs = echecs + 1;
    if echecs >= echecs_max && etat != EtatSonde::EnEchec {
        return (
            EtatSonde::EnEchec,
            echecs,
            Some(GenreEvenement::SondeEnEchec),
        );
    }
    (etat, echecs, None)
}

pub fn jours_restants(expire: i64, maintenant: i64) -> i64 {
    (expire - maintenant).div_euclid(86_400)
}

fn cible(id: i64) -> String {
    format!("probe:{id}")
}

pub async fn executer(state: &AppState, s: &Sonde, le: DateTime<Utc>) -> Vec<Evenement> {
    let c = sonder(&state.sondes().client(), &s.definition).await;
    let (etat, echecs, genre) =
        transition(s.etat, s.echecs, c.ok, s.definition.failures_before_down);
    let mut evenements = vec![];
    let url = &s.definition.url;
    if let Some(genre) = genre {
        let message = match genre {
            GenreEvenement::SondeEnEchec => format!(
                "{url} en échec ({echecs} contrôles de suite) : {}",
                c.erreur.as_deref().unwrap_or("échec")
            ),
            _ => format!("{url} de nouveau disponible"),
        };
        evenements.push(Evenement {
            le,
            genre,
            cible: cible(s.id),
            conteneur: None,
            mesure: Some("probe".into()),
            valeur: c.code.map(f64::from),
            seuil: None,
            message,
        });
    }
    let seuil = state.config().cert_alerte_jours;
    let mut cert_alerte = s.cert_alerte;
    if let Some(expire) = c.cert_expire {
        let jours = jours_restants(expire, le.timestamp());
        if jours < seuil && !cert_alerte {
            cert_alerte = true;
            evenements.push(Evenement {
                le,
                genre: GenreEvenement::Certificat,
                cible: cible(s.id),
                conteneur: None,
                mesure: Some("certificate_days_left".into()),
                valeur: Some(jours as f64),
                seuil: Some(seuil as f64),
                message: format!(
                    "certificat de {} : expire dans {jours} jours (seuil {seuil})",
                    reqwest::Url::parse(url)
                        .ok()
                        .and_then(|u| u.host_str().map(str::to_string))
                        .unwrap_or_else(|| url.clone())
                ),
            });
        } else if jours >= seuil {
            cert_alerte = false;
        }
    }
    let maj = depot::Mise {
        etat,
        echecs,
        cert_expire: c.cert_expire.or(s.cert_expire.map(|d| d.timestamp())),
        cert_alerte,
    };
    if let Err(e) = depot::noter(state.base(), s.id, le.timestamp(), &c, &maj).await {
        tracing::warn!("sonde {} : résultat non enregistré ({e})", s.id);
    }
    evenements
}

pub async fn tour(state: &AppState, le: DateTime<Utc>) -> Vec<Evenement> {
    let dues = match depot::dues(state.base(), le.timestamp()).await {
        Ok(d) => d,
        Err(e) => {
            tracing::warn!("sondes illisibles : {e}");
            return vec![];
        }
    };
    let evenements: Vec<Evenement> = futures_util::stream::iter(dues)
        .map(|s| async move { executer(state, &s, le).await })
        .buffer_unordered(EN_PARALLELE)
        .collect::<Vec<_>>()
        .await
        .into_iter()
        .flatten()
        .collect();
    if let Err(e) = depot::purger(state.base(), le.timestamp()).await {
        tracing::warn!("sondes : purge en échec ({e})");
    }
    crate::metriques::publier(state, &evenements).await;
    evenements
}

pub async fn planifier(state: &AppState) {
    let mut t = tokio::time::interval(PERIODE);
    t.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        t.tick().await;
        tour(state, Utc::now()).await;
    }
}
