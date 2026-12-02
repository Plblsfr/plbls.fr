use std::{
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    pin::Pin,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{extract::State, response::Response};
use chrono::{DateTime, TimeDelta, Utc};
use serde::Serialize;
use serde_json::{Value, json};

use crate::{
    config::Config,
    droits::Droits,
    etat::AppState,
    garde::Personne,
    http::{Erreur, ok},
    identite::Identite,
};

pub const PERIODE: Duration = Duration::from_secs(15);
pub const DELAI_SONDE: Duration = Duration::from_secs(5);
pub const DUREE_DEFAUT: TimeDelta = TimeDelta::hours(1);
pub const DUREE_MIN: TimeDelta = TimeDelta::minutes(1);
pub const DUREE_MAX: TimeDelta = TimeDelta::hours(24);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Raison {
    Desactivee,
    Forcee,
    AegisAbsent,
    PremiereSonde,
    GatewayInjoignable,
    AegisInjoignable,
    Connectee,
}

impl Raison {
    pub fn code(self) -> &'static str {
        match self {
            Raison::Desactivee => "disabled",
            Raison::Forcee => "forced",
            Raison::AegisAbsent => "aegis_not_configured",
            Raison::PremiereSonde => "probing",
            Raison::GatewayInjoignable => "gateway_unreachable",
            Raison::AegisInjoignable => "aegis_unreachable",
            Raison::Connectee => "connected",
        }
    }

    pub fn message(self) -> &'static str {
        match self {
            Raison::Desactivee => "console désactivée (QUAI_CONSOLE_TOKEN_FILE=off)",
            Raison::Forcee => "console ouverte sur l'hôte (quai console ouvrir)",
            Raison::AegisAbsent => {
                "console ouverte : aegis n'est pas configuré (AEGIS_TOKEN_QUAI absent), Estompe ne peut pas piloter Quai"
            }
            Raison::PremiereSonde => {
                "console ouverte en attendant la première sonde de la gateway et d'aegis"
            }
            Raison::GatewayInjoignable => {
                "console ouverte : la gateway (QUAI_GATEWAY_URL) est injoignable, Estompe ne peut pas piloter Quai"
            }
            Raison::AegisInjoignable => {
                "console ouverte : aegis est injoignable, Estompe ne peut pas piloter Quai"
            }
            Raison::Connectee => {
                "console fermée : la gateway et aegis répondent, Quai se pilote depuis Estompe (sudo quai console ouvrir pour l'ouvrir quand même)"
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Releve {
    pub gateway: bool,
    pub aegis: Option<bool>,
    pub le: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Statut {
    pub open: bool,
    #[serde(serialize_with = "code")]
    pub reason: Raison,
    pub message: &'static str,
    pub forced_until: Option<DateTime<Utc>>,
    pub checked_at: Option<DateTime<Utc>>,
    pub gateway: Option<bool>,
    pub aegis: Option<bool>,
    pub token: bool,
    pub estompe: Option<String>,
}

fn code<S: serde::Serializer>(r: &Raison, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(r.code())
}

pub type Decision = (bool, Raison, Option<DateTime<Utc>>);

pub fn decider(
    desactivee: bool,
    forcee: Option<DateTime<Utc>>,
    aegis_configure: bool,
    releve: Option<&Releve>,
    maintenant: DateTime<Utc>,
) -> Decision {
    if desactivee {
        return (false, Raison::Desactivee, None);
    }
    if let Some(f) = forcee.filter(|f| *f > maintenant) {
        return (true, Raison::Forcee, Some(f));
    }
    if !aegis_configure {
        return (true, Raison::AegisAbsent, None);
    }
    let raison = match releve {
        None => Raison::PremiereSonde,
        Some(r) if !r.gateway => Raison::GatewayInjoignable,
        Some(r) if r.aegis != Some(true) => Raison::AegisInjoignable,
        Some(_) => Raison::Connectee,
    };
    (raison != Raison::Connectee, raison, None)
}

pub type FutBool<'a> = Pin<Box<dyn Future<Output = bool> + Send + 'a>>;

pub trait Sondeur: Send + Sync {
    fn gateway(&self) -> FutBool<'_>;
    fn aegis(&self) -> FutBool<'_>;
}

pub trait Horloge: Send + Sync {
    fn maintenant(&self) -> DateTime<Utc>;
}

pub struct HorlogeSysteme;

impl Horloge for HorlogeSysteme {
    fn maintenant(&self) -> DateTime<Utc> {
        Utc::now()
    }
}

pub struct SondeurHttp {
    http: reqwest::Client,
    gateway: String,
    aegis: Option<String>,
}

impl SondeurHttp {
    pub fn new(cfg: &Config, http: reqwest::Client) -> Self {
        Self {
            http,
            gateway: format!("{}/auth/me", cfg.gateway_url),
            aegis: cfg.aegis.as_ref().map(|(u, _)| format!("{u}/health")),
        }
    }
}

impl Sondeur for SondeurHttp {
    fn gateway(&self) -> FutBool<'_> {
        Box::pin(async move {
            match self
                .http
                .get(&self.gateway)
                .timeout(DELAI_SONDE)
                .send()
                .await
            {
                Ok(r) => matches!(r.status().as_u16(), 200 | 401 | 403),
                Err(_) => false,
            }
        })
    }

    fn aegis(&self) -> FutBool<'_> {
        Box::pin(async move {
            let Some(url) = &self.aegis else {
                return false;
            };
            match self.http.get(url).timeout(DELAI_SONDE).send().await {
                Ok(r) => r.status().is_success(),
                Err(_) => false,
            }
        })
    }
}

pub fn fichier_force(jeton: &Path) -> PathBuf {
    jeton.with_extension("ouverture")
}

pub fn lire_force(jeton: &Path) -> Option<DateTime<Utc>> {
    let chemin = fichier_force(jeton);
    let texte = match std::fs::read_to_string(&chemin) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => {
            tracing::warn!(
                "ouverture forcée de la console {} illisible : {e}",
                chemin.display()
            );
            return None;
        }
    };
    let v: Value = serde_json::from_str(&texte).ok()?;
    v["until"]
        .as_str()
        .and_then(|t| DateTime::parse_from_rfc3339(t).ok())
        .map(|d| d.with_timezone(&Utc))
}

pub fn lire_duree(texte: &str) -> Result<TimeDelta, String> {
    let invalide =
        || format!("durée invalide : {texte} (par exemple 30m, 1h, 2h30m ; de 1m à 24h)");
    let mut total = TimeDelta::zero();
    let mut nombre = String::new();
    for c in texte.trim().chars() {
        if c.is_ascii_digit() {
            nombre.push(c);
            continue;
        }
        let n: i64 = nombre.parse().map_err(|_| invalide())?;
        nombre.clear();
        total += match c {
            's' => TimeDelta::seconds(n),
            'm' => TimeDelta::minutes(n),
            'h' => TimeDelta::hours(n),
            _ => return Err(invalide()),
        };
    }
    if !nombre.is_empty() || total < DUREE_MIN || total > DUREE_MAX {
        return Err(invalide());
    }
    Ok(total)
}

pub fn ouvrir(
    jeton: &Path,
    duree: TimeDelta,
    maintenant: DateTime<Utc>,
) -> Result<DateTime<Utc>, String> {
    let chemin = fichier_force(jeton);
    let jusqu_a = chrono::SubsecRound::trunc_subsecs(maintenant + duree, 0);
    let provisoire = jeton.with_extension("ouverture.tmp");
    let _ = std::fs::remove_file(&provisoire);
    let ecrire = || -> std::io::Result<()> {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o644)
            .open(&provisoire)?;
        f.write_all(
            format!(
                "{}\n",
                json!({ "until": jusqu_a.to_rfc3339_opts(chrono::SecondsFormat::Secs, true) })
            )
            .as_bytes(),
        )?;
        f.sync_all()?;
        std::fs::rename(&provisoire, &chemin)
    };
    ecrire().map_err(|e| format!("{} : {e}", chemin.display()))?;
    Ok(jusqu_a)
}

pub fn fermer(jeton: &Path) -> Result<bool, String> {
    let chemin = fichier_force(jeton);
    match std::fs::remove_file(&chemin) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("{} : {e}", chemin.display())),
    }
}

pub struct Ouverture {
    jeton: Option<PathBuf>,
    aegis: bool,
    estompe: Option<String>,
    sondeur: Arc<dyn Sondeur>,
    horloge: Arc<dyn Horloge>,
    releve: Mutex<Option<Releve>>,
    dernier: Mutex<Option<Decision>>,
}

impl Ouverture {
    pub fn new(cfg: &Config, http: reqwest::Client) -> Self {
        Self::avec(
            cfg,
            Arc::new(SondeurHttp::new(cfg, http)),
            Arc::new(HorlogeSysteme),
        )
    }

    pub fn avec(cfg: &Config, sondeur: Arc<dyn Sondeur>, horloge: Arc<dyn Horloge>) -> Self {
        Self {
            jeton: cfg.console.clone(),
            aegis: cfg.aegis.is_some(),
            estompe: cfg.estompe_public.clone(),
            sondeur,
            horloge,
            releve: Mutex::default(),
            dernier: Mutex::default(),
        }
    }

    pub fn statut(&self) -> Statut {
        let maintenant = self.horloge.maintenant();
        let releve = *self.releve.lock().unwrap();
        let forcee = self.jeton.as_deref().and_then(lire_force);
        let (open, reason, forced_until) = decider(
            self.jeton.is_none(),
            forcee,
            self.aegis,
            releve.as_ref(),
            maintenant,
        );
        Statut {
            open,
            reason,
            message: reason.message(),
            forced_until,
            checked_at: releve.map(|r| r.le),
            gateway: releve.map(|r| r.gateway),
            aegis: releve.and_then(|r| r.aegis),
            token: self.jeton.as_deref().is_some_and(Path::exists),
            estompe: self.estompe.clone(),
        }
    }

    pub async fn sonder(&self) -> Releve {
        let (gateway, aegis) = if self.aegis {
            let (g, a) = tokio::join!(self.sondeur.gateway(), self.sondeur.aegis());
            (g, Some(a))
        } else {
            (self.sondeur.gateway().await, None)
        };
        let r = Releve {
            gateway,
            aegis,
            le: self.horloge.maintenant(),
        };
        *self.releve.lock().unwrap() = Some(r);
        r
    }

    pub fn changement(&self) -> Option<Statut> {
        let s = self.statut();
        let cle = (s.open, s.reason, s.forced_until);
        let mut d = self.dernier.lock().unwrap();
        if d.as_ref() == Some(&cle) {
            return None;
        }
        *d = Some(cle);
        Some(s)
    }
}

pub fn systeme() -> Personne {
    Personne {
        identite: Identite {
            sub: "quai".into(),
            nom: "Quai".into(),
            email: String::new(),
        },
        droits: Droits::default(),
    }
}

pub async fn tour(state: &AppState) {
    let o = state.console();
    if o.jeton.is_some() {
        o.sonder().await;
    }
    let Some(s) = o.changement() else {
        return;
    };
    let action = if s.open {
        "console.open"
    } else {
        "console.close"
    };
    tracing::info!("{}", s.message);
    crate::journal::noter(
        state.base(),
        &systeme(),
        action,
        "console",
        json!({ "reason": s.reason.code(), "forced_until": s.forced_until, "gateway": s.gateway, "aegis": s.aegis }),
        &Ok::<(), Erreur>(()),
    )
    .await;
}

pub async fn planifier(state: &AppState) {
    let mut t = tokio::time::interval(PERIODE);
    t.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        t.tick().await;
        tour(state).await;
    }
}

pub async fn statut(State(state): State<AppState>) -> Response {
    ok(&state.console().statut())
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;

    struct Simule {
        gateway: AtomicBool,
        aegis: AtomicBool,
    }

    impl Sondeur for Simule {
        fn gateway(&self) -> FutBool<'_> {
            let v = self.gateway.load(Ordering::SeqCst);
            Box::pin(async move { v })
        }

        fn aegis(&self) -> FutBool<'_> {
            let v = self.aegis.load(Ordering::SeqCst);
            Box::pin(async move { v })
        }
    }

    struct Fixe(Mutex<DateTime<Utc>>);

    impl Horloge for Fixe {
        fn maintenant(&self) -> DateTime<Utc> {
            *self.0.lock().unwrap()
        }
    }

    fn t0() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-12-02T10:00:00Z")
            .unwrap()
            .with_timezone(&Utc)
    }

    fn releve(gateway: bool, aegis: Option<bool>) -> Releve {
        Releve {
            gateway,
            aegis,
            le: t0(),
        }
    }

    #[test]
    fn decision_selon_les_sondes_et_le_forcage() {
        let ok = releve(true, Some(true));
        let d = |des, f, a, r: Option<&Releve>| decider(des, f, a, r, t0());
        assert_eq!(
            d(false, None, true, Some(&ok)),
            (false, Raison::Connectee, None)
        );
        assert_eq!(
            d(false, None, true, None),
            (true, Raison::PremiereSonde, None)
        );
        assert_eq!(
            d(false, None, true, Some(&releve(false, Some(true)))),
            (true, Raison::GatewayInjoignable, None)
        );
        assert_eq!(
            d(false, None, true, Some(&releve(true, Some(false)))),
            (true, Raison::AegisInjoignable, None)
        );
        assert_eq!(
            d(false, None, false, Some(&releve(true, None))),
            (true, Raison::AegisAbsent, None)
        );
        let plus_tard = t0() + TimeDelta::minutes(5);
        assert_eq!(
            d(false, Some(plus_tard), true, Some(&ok)),
            (true, Raison::Forcee, Some(plus_tard))
        );
        assert_eq!(
            d(false, Some(t0()), true, Some(&ok)),
            (false, Raison::Connectee, None)
        );
        assert_eq!(
            d(true, Some(plus_tard), true, None),
            (false, Raison::Desactivee, None)
        );
    }

    #[test]
    fn durees_lues() {
        assert_eq!(lire_duree("1h").unwrap(), TimeDelta::hours(1));
        assert_eq!(lire_duree("2h30m").unwrap(), TimeDelta::minutes(150));
        assert_eq!(lire_duree("90s").unwrap(), TimeDelta::seconds(90));
        for faux in ["", "10", "30s", "25h", "1j", "h", "1h-", "-1h"] {
            assert!(lire_duree(faux).is_err(), "{faux}");
        }
    }

    #[tokio::test]
    async fn ouverture_automatique_puis_forcee_et_fermee() {
        let d = tempfile::tempdir().unwrap();
        let jeton = d.path().join("console.hash");
        let mut cfg = Config::from_env(|_| None).unwrap();
        cfg.console = Some(jeton.clone());
        cfg.aegis = Some(("http://127.0.0.1:9".into(), "j".into()));
        let sondes = Arc::new(Simule {
            gateway: AtomicBool::new(true),
            aegis: AtomicBool::new(true),
        });
        let horloge = Arc::new(Fixe(Mutex::new(t0())));
        let o = Ouverture::avec(&cfg, sondes.clone(), horloge.clone());
        assert_eq!(o.statut().reason, Raison::PremiereSonde);
        assert!(o.changement().unwrap().open);
        o.sonder().await;
        let s = o.changement().unwrap();
        assert!(!s.open && s.reason == Raison::Connectee && !s.token);
        assert_eq!(s.checked_at, Some(t0()));
        assert!(o.changement().is_none());
        sondes.aegis.store(false, Ordering::SeqCst);
        o.sonder().await;
        assert_eq!(o.changement().unwrap().reason, Raison::AegisInjoignable);
        sondes.aegis.store(true, Ordering::SeqCst);
        o.sonder().await;
        assert!(!o.changement().unwrap().open);
        let jusqu_a = ouvrir(&jeton, TimeDelta::minutes(30), t0()).unwrap();
        assert_eq!(jusqu_a, t0() + TimeDelta::minutes(30));
        let contenu = std::fs::read_to_string(fichier_force(&jeton)).unwrap();
        assert!(contenu.contains("until") && !contenu.contains("qc_"));
        let s = o.changement().unwrap();
        assert!(s.open && s.reason == Raison::Forcee && s.forced_until == Some(jusqu_a));
        *horloge.0.lock().unwrap() = t0() + TimeDelta::minutes(31);
        assert!(!o.changement().unwrap().open);
        ouvrir(&jeton, TimeDelta::hours(1), t0()).unwrap();
        *horloge.0.lock().unwrap() = t0();
        assert!(o.statut().open);
        assert!(fermer(&jeton).unwrap());
        assert!(!fermer(&jeton).unwrap());
        assert_eq!(o.statut().reason, Raison::Connectee);
        std::fs::write(fichier_force(&jeton), "pas du json").unwrap();
        assert!(!o.statut().open);
    }

    #[tokio::test]
    async fn sondes_http_sur_des_serveurs_locaux() {
        let gateway = crate::testutil::faux(|r| match r.chemin.as_str() {
            "/auth/me" => (401, json!({})),
            _ => (404, json!({})),
        })
        .await;
        let aegis = crate::testutil::faux(|r| match r.chemin.as_str() {
            "/health" => (200, json!({"status": "ok"})),
            _ => (404, json!({})),
        })
        .await;
        let panne = crate::testutil::faux(|_| (502, json!({}))).await;
        let mut cfg = Config::from_env(|_| None).unwrap();
        cfg.gateway_url = gateway.url.clone();
        cfg.aegis = Some((aegis.url.clone(), "j".into()));
        let s = SondeurHttp::new(&cfg, crate::etat::client_http());
        assert!(s.gateway().await && s.aegis().await);
        cfg.gateway_url = panne.url.clone();
        cfg.aegis = Some((panne.url.clone(), "j".into()));
        let s = SondeurHttp::new(&cfg, crate::etat::client_http());
        assert!(!s.gateway().await && !s.aegis().await);
        cfg.gateway_url = "http://127.0.0.1:9".into();
        cfg.aegis = None;
        let s = SondeurHttp::new(&cfg, crate::etat::client_http());
        assert!(!s.gateway().await && !s.aegis().await);
    }
}
