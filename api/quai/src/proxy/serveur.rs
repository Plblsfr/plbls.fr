use std::{
    convert::Infallible,
    net::SocketAddr,
    os::fd::{FromRawFd, RawFd},
    sync::Arc,
    time::Duration,
};

use hyper::service::service_fn;
use hyper_util::{
    rt::{TokioExecutor, TokioIo, TokioTimer},
    server::conn::auto,
};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::TcpListener,
    sync::watch,
};
use tokio_rustls::TlsAcceptor;
use tokio_util::task::TaskTracker;

use super::{
    passerelle::{Connexion, Passerelle},
    tls::{Certificats, config_serveur},
};

pub const DELAI_POIGNEE_TLS: Duration = Duration::from_secs(10);
pub const DELAI_ARRET: Duration = Duration::from_secs(25);

pub struct Ecouteurs {
    pub http: TcpListener,
    pub https: TcpListener,
}

pub fn ecouteurs_systemd(
    listen_pid: Option<&str>,
    listen_fds: Option<&str>,
) -> Result<Option<[RawFd; 2]>, String> {
    let Some(n) = listen_fds else {
        return Ok(None);
    };
    if let Some(pid) = listen_pid
        && pid.parse::<u32>().ok() != Some(std::process::id())
    {
        return Ok(None);
    }
    if n.parse::<u32>().ok() != Some(2) {
        return Err(format!(
            "LISTEN_FDS={n} : deux sockets attendues (http et https, quai-proxy.socket)"
        ));
    }
    Ok(Some([3, 4]))
}

pub fn inverser(ports: [u16; 2]) -> bool {
    ports[0] == 443 || ports[1] == 80
}

pub fn ordonner(a: TcpListener, b: TcpListener) -> Ecouteurs {
    let port = |l: &TcpListener| l.local_addr().map(|a| a.port()).unwrap_or_default();
    if inverser([port(&a), port(&b)]) {
        Ecouteurs { http: b, https: a }
    } else {
        Ecouteurs { http: a, https: b }
    }
}

pub fn depuis_fd(fd: RawFd) -> std::io::Result<TcpListener> {
    let l = unsafe { std::net::TcpListener::from_raw_fd(fd) };
    l.set_nonblocking(true)?;
    TcpListener::from_std(l)
}

pub struct Proxy {
    passerelle: Arc<Passerelle>,
    tls: TlsAcceptor,
}

impl Proxy {
    pub fn new(passerelle: Passerelle, certificats: Arc<Certificats>) -> Self {
        Self {
            passerelle: Arc::new(passerelle),
            tls: TlsAcceptor::from(config_serveur(certificats)),
        }
    }
}

async fn servir_connexion<I>(
    io: I,
    passerelle: Arc<Passerelle>,
    connexion: Connexion,
    mut arret: watch::Receiver<bool>,
) where
    I: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let mut b = auto::Builder::new(TokioExecutor::new());
    b.http1().timer(TokioTimer::new());
    b.http2().timer(TokioTimer::new());
    if !connexion.tls {
        b = b.http1_only();
    }
    let service = service_fn(move |req| {
        let passerelle = passerelle.clone();
        let connexion = connexion.clone();
        async move { Ok::<_, Infallible>(passerelle.traiter(req, &connexion).await) }
    });
    let conn = b.serve_connection_with_upgrades(TokioIo::new(io), service);
    tokio::pin!(conn);
    let fin = tokio::select! {
        r = conn.as_mut() => r,
        _ = arret.changed() => {
            conn.as_mut().graceful_shutdown();
            conn.await
        }
    };
    if let Err(e) = fin {
        tracing::debug!("connexion : {e}");
    }
}

async fn accepter(
    ecouteur: TcpListener,
    tls: Option<TlsAcceptor>,
    passerelle: Arc<Passerelle>,
    taches: TaskTracker,
    mut arret: watch::Receiver<bool>,
) {
    loop {
        let (tcp, client): (_, SocketAddr) = tokio::select! {
            r = ecouteur.accept() => match r {
                Ok(c) => c,
                Err(e) => {
                    tracing::warn!("accept : {e}");
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    continue;
                }
            },
            _ = arret.changed() => return,
        };
        tcp.set_nodelay(true).ok();
        let passerelle = passerelle.clone();
        let tls = tls.clone();
        let arret = arret.clone();
        let connexion = Connexion {
            client,
            tls: tls.is_some(),
            taches: taches.clone(),
        };
        taches.spawn(async move {
            match tls {
                None => servir_connexion(tcp, passerelle, connexion, arret).await,
                Some(a) => match tokio::time::timeout(DELAI_POIGNEE_TLS, a.accept(tcp)).await {
                    Ok(Ok(t)) => servir_connexion(t, passerelle, connexion, arret).await,
                    Ok(Err(e)) => tracing::debug!("poignée TLS refusée : {e}"),
                    Err(_) => {}
                },
            }
        });
    }
}

pub async fn servir(proxy: Proxy, ecouteurs: Ecouteurs, arret: impl Future<Output = ()>) {
    let (signal, ecoute) = watch::channel(false);
    let taches = TaskTracker::new();
    let http = tokio::spawn(accepter(
        ecouteurs.http,
        None,
        proxy.passerelle.clone(),
        taches.clone(),
        ecoute.clone(),
    ));
    let https = tokio::spawn(accepter(
        ecouteurs.https,
        Some(proxy.tls.clone()),
        proxy.passerelle.clone(),
        taches.clone(),
        ecoute,
    ));
    arret.await;
    signal.send(true).ok();
    http.await.ok();
    https.await.ok();
    taches.close();
    if tokio::time::timeout(DELAI_ARRET, taches.wait())
        .await
        .is_err()
    {
        tracing::warn!("{} connexions coupées à l'arrêt", taches.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sockets_systemd() {
        let pid = std::process::id().to_string();
        assert_eq!(ecouteurs_systemd(None, None), Ok(None));
        assert_eq!(ecouteurs_systemd(Some("1"), Some("2")), Ok(None));
        assert_eq!(ecouteurs_systemd(Some(&pid), Some("2")), Ok(Some([3, 4])));
        assert_eq!(ecouteurs_systemd(None, Some("2")), Ok(Some([3, 4])));
        assert!(ecouteurs_systemd(Some(&pid), Some("1")).is_err());
        assert!(!inverser([80, 443]));
        assert!(inverser([443, 80]));
        assert!(!inverser([8080, 8443]));
    }
}
