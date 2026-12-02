use std::{
    future::Future,
    net::IpAddr,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    pin::Pin,
    sync::Arc,
    time::Duration,
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::SqlitePool;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::{UnixListener, UnixStream},
    task::JoinHandle,
};

use super::{
    acme::Acme,
    aiguilleur::{Aiguilleur, Drainage},
    route,
    table::TableRoutage,
};

pub const PERIODE_RECHARGEMENT: Duration = Duration::from_secs(5);
pub const DRAINAGE_MAX: Duration = Duration::from_secs(3600);
const DELAI_CONNEXION: Duration = Duration::from_secs(2);
const DELAI_REPONSE: Duration = Duration::from_secs(10);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum Commande {
    Reload,
    Drain { target: IpAddr, timeout_ms: u64 },
    Status,
    Restart,
}

pub async fn charger_table(base: &SqlitePool) -> Result<TableRoutage, String> {
    let routes = route::lister(base).await.map_err(|e| e.message)?;
    let cibles = route::cibles(base).await.map_err(|e| e.message)?;
    Ok(TableRoutage::new(&routes, cibles))
}

pub struct Rechargeur {
    base: SqlitePool,
    aiguilleur: Arc<Aiguilleur>,
    acme: Option<Arc<Acme>>,
    verrou: tokio::sync::Mutex<()>,
    redemarrage: Arc<tokio::sync::Notify>,
}

impl Rechargeur {
    pub fn new(base: SqlitePool, aiguilleur: Arc<Aiguilleur>, acme: Option<Arc<Acme>>) -> Self {
        Self {
            base,
            aiguilleur,
            acme,
            verrou: tokio::sync::Mutex::new(()),
            redemarrage: Arc::default(),
        }
    }

    pub fn redemarrage(&self) -> Arc<tokio::sync::Notify> {
        self.redemarrage.clone()
    }

    pub async fn recharger(&self) -> Result<usize, String> {
        let _g = self.verrou.lock().await;
        let table = charger_table(&self.base).await?;
        let n = table.routes();
        let domaines: Vec<String> = table.domaines().map(str::to_string).collect();
        if self.aiguilleur.remplacer(table) {
            tracing::info!("table de routage rechargée : {n} routes");
            if let Some(a) = &self.acme
                && !a.a_obtenir(&domaines, chrono::Utc::now()).is_empty()
            {
                a.reveil.notify_one();
            }
        }
        Ok(n)
    }

    pub async fn boucle(self: Arc<Self>) {
        let mut t = tokio::time::interval(PERIODE_RECHARGEMENT);
        t.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            t.tick().await;
            if let Err(e) = self.recharger().await {
                tracing::warn!("table de routage non rechargée : {e}");
            }
        }
    }

    async fn traiter(&self, c: Commande) -> Value {
        match c {
            Commande::Reload => match self.recharger().await {
                Ok(n) => json!({"ok": true, "routes": n}),
                Err(e) => json!({"ok": false, "error": e}),
            },
            Commande::Drain { target, timeout_ms } => {
                let delai = Duration::from_millis(timeout_ms).min(DRAINAGE_MAX);
                match self.aiguilleur.drainer(target, delai).await {
                    Ok(d) => {
                        json!({"ok": true, "remaining": d.restantes, "waited_ms": d.attendu_ms})
                    }
                    Err(e) => json!({"ok": false, "error": e.to_string()}),
                }
            }
            Commande::Status => {
                let t = self.aiguilleur.table();
                json!({
                    "ok": true,
                    "version": env!("CARGO_PKG_VERSION"),
                    "routes": t.routes(),
                    "targets": t.cibles(),
                    "open": self.aiguilleur.toutes_ouvertes()
                        .into_iter()
                        .map(|(ip, n)| (ip.to_string(), n))
                        .collect::<std::collections::BTreeMap<_, _>>(),
                })
            }
            Commande::Restart => {
                tracing::info!("redémarrage demandé par Quai");
                json!({"ok": true, "version": env!("CARGO_PKG_VERSION")})
            }
        }
    }
}

async fn session(flux: UnixStream, r: Arc<Rechargeur>) {
    let (lecture, mut ecriture) = flux.into_split();
    let mut lignes = BufReader::new(lecture).lines();
    while let Ok(Some(l)) = lignes.next_line().await {
        let commande = serde_json::from_str::<Commande>(&l);
        let redemarrer = matches!(commande, Ok(Commande::Restart));
        let reponse = match commande {
            Ok(c) => r.traiter(c).await,
            Err(e) => json!({"ok": false, "error": format!("commande illisible : {e}")}),
        };
        let mut texte = reponse.to_string();
        texte.push('\n');
        let ecrit = ecriture.write_all(texte.as_bytes()).await;
        if redemarrer {
            ecriture.flush().await.ok();
            r.redemarrage.notify_one();
            return;
        }
        if ecrit.is_err() {
            return;
        }
    }
}

pub fn ecouter(chemin: &Path, r: Arc<Rechargeur>) -> std::io::Result<JoinHandle<()>> {
    if chemin.exists() {
        std::fs::remove_file(chemin)?;
    }
    let l = UnixListener::bind(chemin)?;
    std::fs::set_permissions(chemin, std::fs::Permissions::from_mode(0o660))?;
    Ok(tokio::spawn(async move {
        loop {
            match l.accept().await {
                Ok((flux, _)) => {
                    tokio::spawn(session(flux, r.clone()));
                }
                Err(e) => {
                    tracing::warn!("socket de contrôle : {e}");
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            }
        }
    }))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErreurProxy {
    Injoignable(String),
    Refus(String),
}

impl std::fmt::Display for ErreurProxy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErreurProxy::Injoignable(m) => write!(f, "quai-proxy injoignable : {m}"),
            ErreurProxy::Refus(m) => write!(f, "quai-proxy refuse : {m}"),
        }
    }
}

pub type FutProxy<'a, T> = Pin<Box<dyn Future<Output = Result<T, ErreurProxy>> + Send + 'a>>;

pub trait Aiguillage: Send + Sync {
    fn recharger(&self) -> FutProxy<'_, usize>;
    fn drainer(&self, cible: IpAddr, delai: Duration) -> FutProxy<'_, Drainage>;
    fn version(&self) -> FutProxy<'_, String> {
        Box::pin(async { Err(ErreurProxy::Injoignable("non pris en charge".into())) })
    }
    fn redemarrer(&self) -> FutProxy<'_, ()> {
        Box::pin(async { Err(ErreurProxy::Injoignable("non pris en charge".into())) })
    }
}

pub struct ClientProxy {
    socket: PathBuf,
}

impl ClientProxy {
    pub fn new(socket: impl Into<PathBuf>) -> Self {
        Self {
            socket: socket.into(),
        }
    }

    pub async fn envoyer(&self, c: &Commande, attente: Duration) -> Result<Value, ErreurProxy> {
        let injoignable = |e: String| ErreurProxy::Injoignable(e);
        let mut flux = tokio::time::timeout(DELAI_CONNEXION, UnixStream::connect(&self.socket))
            .await
            .map_err(|_| injoignable("délai de connexion dépassé".into()))?
            .map_err(|e| injoignable(format!("{} : {e}", self.socket.display())))?;
        let mut texte = serde_json::to_string(c).map_err(|e| injoignable(e.to_string()))?;
        texte.push('\n');
        flux.write_all(texte.as_bytes())
            .await
            .map_err(|e| injoignable(e.to_string()))?;
        let mut ligne = String::new();
        tokio::time::timeout(attente, BufReader::new(flux).read_line(&mut ligne))
            .await
            .map_err(|_| injoignable("pas de réponse dans le délai".into()))?
            .map_err(|e| injoignable(e.to_string()))?;
        let v: Value = serde_json::from_str(&ligne)
            .map_err(|e| injoignable(format!("réponse illisible : {e}")))?;
        if v["ok"] != json!(true) {
            return Err(ErreurProxy::Refus(
                v["error"].as_str().unwrap_or("erreur inconnue").to_string(),
            ));
        }
        Ok(v)
    }
}

impl Aiguillage for ClientProxy {
    fn version(&self) -> FutProxy<'_, String> {
        Box::pin(async move {
            let v = self.envoyer(&Commande::Status, DELAI_REPONSE).await?;
            Ok(v["version"].as_str().unwrap_or_default().to_string())
        })
    }

    fn redemarrer(&self) -> FutProxy<'_, ()> {
        Box::pin(async move {
            self.envoyer(&Commande::Restart, DELAI_REPONSE).await?;
            Ok(())
        })
    }

    fn recharger(&self) -> FutProxy<'_, usize> {
        Box::pin(async move {
            let v = self.envoyer(&Commande::Reload, DELAI_REPONSE).await?;
            Ok(usize::try_from(v["routes"].as_u64().unwrap_or_default()).unwrap_or_default())
        })
    }

    fn drainer(&self, cible: IpAddr, delai: Duration) -> FutProxy<'_, Drainage> {
        Box::pin(async move {
            let delai = delai.min(DRAINAGE_MAX);
            let v = self
                .envoyer(
                    &Commande::Drain {
                        target: cible,
                        timeout_ms: u64::try_from(delai.as_millis()).unwrap_or(u64::MAX),
                    },
                    delai + DELAI_REPONSE,
                )
                .await?;
            Ok(Drainage {
                restantes: usize::try_from(v["remaining"].as_u64().unwrap_or_default())
                    .unwrap_or_default(),
                attendu_ms: v["waited_ms"].as_u64().unwrap_or_default(),
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commandes_serialisees() {
        assert_eq!(
            serde_json::to_value(Commande::Drain {
                target: "172.18.0.4".parse().unwrap(),
                timeout_ms: 30000,
            })
            .unwrap(),
            json!({"command": "drain", "target": "172.18.0.4", "timeout_ms": 30000})
        );
        assert_eq!(
            serde_json::from_value::<Commande>(json!({"command": "reload"})).unwrap(),
            Commande::Reload
        );
    }

    #[tokio::test]
    async fn proxy_absent() {
        let c = ClientProxy::new("/nulle/part/controle.sock");
        assert!(matches!(
            c.recharger().await,
            Err(ErreurProxy::Injoignable(_))
        ));
    }
}
