use std::{collections::BTreeMap, future::Future, pin::Pin, time::Duration};

use hmac::{Hmac, KeyInit, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use zeroize::Zeroizing;

use super::{
    depot::{self, Vue},
    modele::{GenreCanal, Severite},
};
use crate::etat::AppState;

pub const DELAI: Duration = Duration::from_secs(10);
pub const VERSION_FORMAT: i64 = 1;
const EMBEDS_MAX: usize = 10;

#[derive(Clone, Debug, PartialEq)]
pub struct Notification {
    pub alerte: Vue,
    pub canaux: Vec<i64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Envoi {
    pub test: bool,
    pub alertes: Vec<Vue>,
}

pub struct CanalOuvert {
    pub id: i64,
    pub nom: String,
    pub genre: GenreCanal,
    pub config: Value,
    pub secrets: BTreeMap<String, Zeroizing<String>>,
}

impl CanalOuvert {
    pub fn secret(&self, cle: &str) -> Option<&str> {
        self.secrets.get(cle).map(|s| s.as_str())
    }

    pub fn reglage(&self, cle: &str) -> Option<&str> {
        self.config.get(cle).and_then(Value::as_str)
    }
}

pub type Fut<'a> = Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>>;

pub trait Expediteur: Send + Sync {
    fn envoyer<'a>(
        &'a self,
        state: &'a AppState,
        canal: &'a CanalOuvert,
        envoi: &'a Envoi,
    ) -> Fut<'a>;
}

fn resolue(a: &Vue) -> bool {
    a.status == "resolved"
}

fn etiquette(a: &Vue) -> &'static str {
    if resolue(a) {
        return "résolue";
    }
    match a.severity {
        Severite::Critique => "critique",
        Severite::Avertissement => "avertissement",
        Severite::Info => "info",
    }
}

impl Envoi {
    pub fn test() -> Self {
        Self {
            test: true,
            alertes: vec![],
        }
    }

    pub fn titre(&self) -> String {
        if self.test {
            return "Quai : notification de test".into();
        }
        match self.alertes.as_slice() {
            [a] if resolue(a) => format!("Quai : résolue, {}", a.rule_name),
            [a] => format!("Quai : {}", a.rule_name),
            l => {
                let r = l.iter().filter(|a| resolue(a)).count();
                format!(
                    "Quai : {} alertes ({} en cours, {r} résolues)",
                    l.len(),
                    l.len() - r
                )
            }
        }
    }

    pub fn lignes(&self) -> Vec<String> {
        if self.test {
            return vec!["Ce canal reçoit bien les alertes de Quai.".into()];
        }
        self.alertes
            .iter()
            .map(|a| format!("[{}] {} : {}", etiquette(a), a.rule_name, a.message))
            .collect()
    }

    pub fn texte(&self) -> String {
        self.lignes().join("\n")
    }

    pub fn json(&self) -> Value {
        json!({
            "source": "quai",
            "version": VERSION_FORMAT,
            "test": self.test,
            "sent_at": chrono::Utc::now().to_rfc3339(),
            "title": self.titre(),
            "text": self.texte(),
            "alerts": self.alertes,
        })
    }
}

fn client(state: &AppState) -> reqwest::Client {
    commun::http::client_public(DELAI, state.config().alertes_prives)
}

pub async fn poster(r: reqwest::RequestBuilder) -> Result<(), String> {
    let r = r
        .header("user-agent", concat!("quai/", env!("CARGO_PKG_VERSION")))
        .send()
        .await
        .map_err(|e| commun::http::cause(&e.without_url()))?;
    if r.status().is_success() {
        Ok(())
    } else {
        Err(format!("HTTP {}", r.status().as_u16()))
    }
}

fn manquant(cle: &str) -> String {
    format!("secret {cle} absent")
}

pub fn signature(secret: &str, corps: &[u8]) -> String {
    let mut m = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("clé HMAC");
    m.update(corps);
    format!(
        "sha256={}",
        crate::sauvegarde::hex(&m.finalize().into_bytes())
    )
}

pub struct Webhook;

impl Expediteur for Webhook {
    fn envoyer<'a>(
        &'a self,
        state: &'a AppState,
        canal: &'a CanalOuvert,
        envoi: &'a Envoi,
    ) -> Fut<'a> {
        Box::pin(async move {
            let url = canal.secret("url").ok_or_else(|| manquant("url"))?;
            let corps = serde_json::to_vec(&envoi.json()).unwrap_or_default();
            let mut r = client(state)
                .post(url)
                .header("content-type", "application/json")
                .header("x-quai-event", if envoi.test { "test" } else { "alerts" });
            if let Some(s) = canal.secret("secret") {
                r = r.header("x-quai-signature", signature(s, &corps));
            }
            poster(r.body(corps)).await
        })
    }
}

fn couleur(a: &Vue) -> u32 {
    if resolue(a) {
        return 0x2ecc71;
    }
    match a.severity {
        Severite::Critique => 0xe74c3c,
        Severite::Avertissement => 0xf39c12,
        Severite::Info => 0x3498db,
    }
}

pub fn tronquer(t: &str, n: usize) -> String {
    if t.chars().count() <= n {
        return t.to_string();
    }
    let mut r: String = t.chars().take(n.saturating_sub(1)).collect();
    r.push('…');
    r
}

pub fn discord(envoi: &Envoi) -> Value {
    let mut embeds: Vec<Value> = if envoi.test {
        vec![json!({"title": envoi.titre(), "description": envoi.texte(), "color": 0x3498db})]
    } else {
        let garder = if envoi.alertes.len() > EMBEDS_MAX {
            EMBEDS_MAX - 1
        } else {
            EMBEDS_MAX
        };
        envoi
            .alertes
            .iter()
            .take(garder)
            .map(|a| {
                let titre = if resolue(a) {
                    format!("Résolue : {}", a.rule_name)
                } else {
                    a.rule_name.clone()
                };
                json!({
                    "title": tronquer(&titre, 256),
                    "description": tronquer(&a.message, 4096),
                    "color": couleur(a),
                    "timestamp": a.resolved_at.clone().unwrap_or_else(|| a.started_at.clone()),
                    "footer": {"text": tronquer(&format!("{} · {}", etiquette(a), a.subject), 2048)},
                })
            })
            .collect()
    };
    if envoi.alertes.len() > EMBEDS_MAX {
        embeds.push(json!({
            "title": format!("et {} autres alertes", envoi.alertes.len() - (EMBEDS_MAX - 1)),
            "description": "Le détail est dans la section Quai de l'app.",
            "color": 0x95a5a6,
        }));
    }
    json!({
        "username": "Quai",
        "content": tronquer(&envoi.titre(), 2000),
        "allowed_mentions": {"parse": []},
        "embeds": embeds,
    })
}

pub struct Discord;

impl Expediteur for Discord {
    fn envoyer<'a>(
        &'a self,
        state: &'a AppState,
        canal: &'a CanalOuvert,
        envoi: &'a Envoi,
    ) -> Fut<'a> {
        Box::pin(async move {
            let url = canal.secret("url").ok_or_else(|| manquant("url"))?;
            poster(client(state).post(url).json(&discord(envoi))).await
        })
    }
}

pub fn ntfy(envoi: &Envoi, sujet: &str) -> Value {
    let en_cours: Vec<&Vue> = envoi.alertes.iter().filter(|a| !resolue(a)).collect();
    let (priorite, tags) = if envoi.test {
        (3, vec!["test_tube"])
    } else if en_cours.iter().any(|a| a.severity == Severite::Critique) {
        (5, vec!["rotating_light"])
    } else if en_cours
        .iter()
        .any(|a| a.severity == Severite::Avertissement)
    {
        (4, vec!["warning"])
    } else if en_cours.is_empty() {
        (3, vec!["white_check_mark"])
    } else {
        (3, vec!["information_source"])
    };
    json!({
        "topic": sujet,
        "title": tronquer(&envoi.titre(), 250),
        "message": tronquer(&envoi.texte(), 4000),
        "priority": priorite,
        "tags": tags,
    })
}

pub struct Ntfy;

impl Expediteur for Ntfy {
    fn envoyer<'a>(
        &'a self,
        state: &'a AppState,
        canal: &'a CanalOuvert,
        envoi: &'a Envoi,
    ) -> Fut<'a> {
        Box::pin(async move {
            let serveur = canal
                .reglage("server")
                .unwrap_or(super::modele::NTFY_DEFAUT);
            let sujet = canal.reglage("topic").ok_or("config.topic absent")?;
            let mut r = client(state)
                .post(format!("{}/", serveur.trim_end_matches('/')))
                .json(&ntfy(envoi, sujet));
            if let Some(j) = canal.secret("token") {
                r = r.bearer_auth(j);
            }
            poster(r).await
        })
    }
}

pub struct Courriel;

impl Expediteur for Courriel {
    fn envoyer<'a>(
        &'a self,
        state: &'a AppState,
        canal: &'a CanalOuvert,
        envoi: &'a Envoi,
    ) -> Fut<'a> {
        Box::pin(async move {
            let smtp = state
                .config()
                .smtp
                .as_ref()
                .ok_or("SMTP non configuré (QUAI_SMTP_HOST, QUAI_SMTP_FROM)")?;
            let a: Vec<String> = canal
                .config
                .get("to")
                .and_then(Value::as_array)
                .map(|l| {
                    l.iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            if a.is_empty() {
                return Err("config.to vide".into());
            }
            let corps = format!(
                "{}\n\n--\nMessage automatique de Quai ; réglages des alertes dans la section Quai de l'app.\n",
                envoi.texte()
            );
            super::smtp::envoyer(smtp, &a, &envoi.titre(), &corps).await
        })
    }
}

pub async fn envoyer_canal(
    state: &AppState,
    id: i64,
    envoi: &Envoi,
    forcer: bool,
    maintenant: i64,
) -> Result<(), String> {
    let base = state.base();
    let c = depot::exiger_canal(base, id).await.map_err(|e| e.message)?;
    if !c.actif && !forcer {
        return Ok(());
    }
    let r = async {
        let secrets = depot::secrets(base, state.coffre(), id)
            .await
            .map_err(|e| e.message)?;
        let ouvert = CanalOuvert {
            id,
            nom: c.nom.clone(),
            genre: c.genre,
            config: c.config.clone(),
            secrets: secrets
                .into_iter()
                .map(|(k, v)| (k, Zeroizing::new(v)))
                .collect(),
        };
        let e = state.alertes().expediteur(c.genre).ok_or_else(|| {
            format!(
                "canal {} non disponible dans cette version de Quai",
                c.genre.cle()
            )
        })?;
        e.envoyer(state, &ouvert, envoi).await
    }
    .await;
    if let Err(m) = &r {
        tracing::warn!(canal = id, "alertes : envoi en échec ({m})");
    }
    depot::noter_envoi(base, id, maintenant, &r).await;
    r
}

pub async fn distribuer(state: &AppState, groupe: Vec<Notification>, maintenant: i64) {
    let mut par_canal: BTreeMap<i64, Vec<Vue>> = BTreeMap::new();
    for n in groupe {
        for c in &n.canaux {
            par_canal.entry(*c).or_default().push(n.alerte.clone());
        }
    }
    let envois = par_canal.into_iter().map(|(id, mut alertes)| async move {
        alertes.sort_by_key(|a| a.id);
        let envoi = Envoi {
            test: false,
            alertes,
        };
        let _ = envoyer_canal(state, id, &envoi, false, maintenant).await;
    });
    futures_util::future::join_all(envois).await;
}
