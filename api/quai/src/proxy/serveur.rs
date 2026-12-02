use std::{
    os::fd::{AsRawFd, FromRawFd, RawFd},
    sync::Arc,
    time::Duration,
};

use pingora::{
    apps::ServerApp,
    listeners::tls::Acceptor,
    protocols::{GetSocketDigest, SocketDigest, Stream, l4::stream::Stream as L4Stream},
    proxy::HttpProxy,
    server::configuration::ServerConf,
};
use tokio::{net::TcpListener, sync::watch};
use tokio_util::task::TaskTracker;

use super::{
    passerelle::Passerelle,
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
    app: Arc<HttpProxy<Passerelle>>,
    tls: Arc<Acceptor>,
}

impl Proxy {
    pub fn new(passerelle: Passerelle, certificats: Arc<Certificats>) -> Self {
        let conf = Arc::new(ServerConf::default());
        Self {
            app: Arc::new(pingora::proxy::http_proxy(&conf, passerelle)),
            tls: Arc::new(Acceptor::from_server_config(config_serveur(certificats))),
        }
    }
}

fn flux(tcp: tokio::net::TcpStream) -> L4Stream {
    let fd = tcp.as_raw_fd();
    tcp.set_nodelay(true).ok();
    let mut s = L4Stream::from(tcp);
    s.set_socket_digest(SocketDigest::from_raw_fd(fd));
    s
}

async fn accepter(
    ecouteur: TcpListener,
    tls: Option<Arc<Acceptor>>,
    app: Arc<HttpProxy<Passerelle>>,
    taches: TaskTracker,
    mut arret: watch::Receiver<bool>,
) {
    loop {
        let (tcp, _) = tokio::select! {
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
        let app = app.clone();
        let tls = tls.clone();
        let arret = arret.clone();
        taches.spawn(async move {
            let l4 = flux(tcp);
            let s: Stream = match tls {
                None => Box::new(l4),
                Some(a) => match tokio::time::timeout(DELAI_POIGNEE_TLS, a.tls_handshake(l4)).await
                {
                    Ok(Ok(t)) => Box::new(t),
                    Ok(Err(e)) => {
                        tracing::debug!("poignée TLS refusée : {e}");
                        return;
                    }
                    Err(_) => return,
                },
            };
            app.process_new(s, &arret).await;
        });
    }
}

pub async fn servir(proxy: Proxy, ecouteurs: Ecouteurs, arret: impl Future<Output = ()>) {
    let (signal, ecoute) = watch::channel(false);
    let taches = TaskTracker::new();
    let http = tokio::spawn(accepter(
        ecouteurs.http,
        None,
        proxy.app.clone(),
        taches.clone(),
        ecoute.clone(),
    ));
    let https = tokio::spawn(accepter(
        ecouteurs.https,
        Some(proxy.tls.clone()),
        proxy.app.clone(),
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
