use std::{
    net::{IpAddr, SocketAddr},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};

use axum::{
    Json, Router,
    extract::ws::{Message, WebSocketUpgrade},
    http::{HeaderMap, StatusCode, Uri},
    routing::get,
};
use futures_util::{SinkExt, StreamExt};
use rustls::{ClientConfig, RootCertStore, pki_types::ServerName};
use serde_json::{Value, json};
use tokio::{net::TcpListener, sync::oneshot, task::JoinHandle};
use tokio_rustls::TlsConnector;

use super::{
    acme::DefisHttp,
    aiguilleur::Aiguilleur,
    cibles,
    controle::{self, Rechargeur},
    passerelle::Passerelle,
    route::{Definition, Options, Route},
    serveur::{self, Ecouteurs, Proxy},
    table::TableRoutage,
    tls::{Certificats, lire_paire, tests::auto_signe},
};
use crate::testutil::env_avec;

const APP: &str = "app.plbls.test";
const AUTRE: &str = "autre.plbls.test";

struct Amont {
    adresse: SocketAddr,
    tache: JoinHandle<()>,
}

impl Drop for Amont {
    fn drop(&mut self) {
        self.tache.abort();
    }
}

fn entetes(h: &HeaderMap) -> Value {
    let lire = |k: &str| {
        h.get_all(k)
            .iter()
            .map(|v| v.to_str().unwrap_or_default().to_string())
            .collect::<Vec<_>>()
            .join(",")
    };
    json!({
        "xff": lire("x-forwarded-for"),
        "proto": lire("x-forwarded-proto"),
        "xhost": lire("x-forwarded-host"),
        "host": lire("host"),
        "forwarded": lire("forwarded"),
        "real_ip": lire("x-real-ip"),
    })
}

async fn amont_sur(ecouteur: TcpListener, nom: &'static str) -> Amont {
    let adresse = ecouteur.local_addr().unwrap();
    let app = Router::new()
        .route(
            "/ws",
            get(move |ws: WebSocketUpgrade| async move {
                ws.on_upgrade(move |mut s| async move {
                    while let Some(Ok(m)) = s.recv().await {
                        if let Message::Text(t) = m {
                            let r = format!("{nom}:{}", t.as_str());
                            if s.send(Message::Text(r.into())).await.is_err() {
                                return;
                            }
                        }
                    }
                })
            }),
        )
        .route(
            "/corps",
            axum::routing::post(|corps: axum::body::Bytes| async move { corps.len().to_string() }),
        )
        .route(
            "/lent",
            get(|| async {
                tokio::time::sleep(Duration::from_secs(5)).await;
                "lent"
            }),
        )
        .fallback(move |h: HeaderMap, uri: Uri| async move {
            let mut v = entetes(&h);
            v["name"] = json!(nom);
            v["path"] = json!(uri.to_string());
            Json(v)
        });
    let tache = tokio::spawn(async move {
        axum::serve(ecouteur, app).await.ok();
    });
    Amont { adresse, tache }
}

async fn amont(nom: &'static str) -> Amont {
    amont_sur(TcpListener::bind("127.0.0.1:0").await.unwrap(), nom).await
}

async fn paire_amonts() -> (Amont, Amont) {
    for _ in 0..20 {
        let a = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = a.local_addr().unwrap().port();
        if let Ok(b) = TcpListener::bind(("127.0.0.2", port)).await {
            return (amont_sur(a, "bleu").await, amont_sur(b, "vert").await);
        }
    }
    panic!("127.0.0.2 indisponible");
}

fn route(id: i64, domaine: &str, prefixe: &str, service: &str, port: u16, o: Options) -> Route {
    Route {
        id,
        definition: Definition {
            domaine: domaine.into(),
            prefixe: prefixe.into(),
            service: service.into(),
            port,
            options: o,
        },
        cree_le: String::new(),
        modifie_le: String::new(),
    }
}

struct Banc {
    http: SocketAddr,
    https: SocketAddr,
    aiguilleur: Arc<Aiguilleur>,
    defis: DefisHttp,
    pems: Vec<String>,
    _arret: oneshot::Sender<()>,
}

async fn banc_avec(aiguilleur: Arc<Aiguilleur>) -> Banc {
    rustls::crypto::ring::default_provider()
        .install_default()
        .ok();
    let certificats = Arc::new(Certificats::default());
    let mut pems = vec![];
    for d in [APP, AUTRE] {
        let (c, k) = auto_signe(&[d]);
        certificats.installer(d, lire_paire(&c, &k).unwrap().cle);
        pems.push(c);
    }
    let defis = DefisHttp::default();
    let proxy = Proxy::new(
        Passerelle::new(aiguilleur.clone(), defis.clone()),
        certificats,
    );
    let http = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let https = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (adr_http, adr_https) = (http.local_addr().unwrap(), https.local_addr().unwrap());
    let (envoi, arret) = oneshot::channel::<()>();
    tokio::spawn(serveur::servir(
        proxy,
        Ecouteurs { http, https },
        async move {
            arret.await.ok();
        },
    ));
    Banc {
        http: adr_http,
        https: adr_https,
        aiguilleur,
        defis,
        pems,
        _arret: envoi,
    }
}

async fn banc(routes: &[Route], cibles: &[(&str, &str)]) -> Banc {
    let cibles = cibles
        .iter()
        .map(|(s, ip)| (s.to_string(), ip.parse().unwrap()))
        .collect();
    banc_avec(Aiguilleur::new(TableRoutage::new(routes, cibles))).await
}

impl Banc {
    fn client(&self) -> reqwest::Client {
        let mut c = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .timeout(Duration::from_secs(10));
        for p in &self.pems {
            c = c.add_root_certificate(reqwest::Certificate::from_pem(p.as_bytes()).unwrap());
        }
        for d in [APP, AUTRE] {
            c = c.resolve(d, SocketAddr::from(([127, 0, 0, 1], 0)));
        }
        c.build().unwrap()
    }

    fn url(&self, domaine: &str, chemin: &str) -> String {
        format!("https://{domaine}:{}{chemin}", self.https.port())
    }

    fn tls(&self, alpn: &[&[u8]]) -> TlsConnector {
        let mut racines = RootCertStore::empty();
        for p in &self.pems {
            racines.add_parsable_certificates(
                rustls::pki_types::CertificateDer::pem_slice_iter(p.as_bytes()).map(Result::unwrap),
            );
        }
        let mut c = ClientConfig::builder()
            .with_root_certificates(racines)
            .with_no_client_auth();
        c.alpn_protocols = alpn.iter().map(|a| a.to_vec()).collect();
        TlsConnector::from(Arc::new(c))
    }
}

use rustls::pki_types::pem::PemObject;

async fn json(r: reqwest::Response) -> (u16, Value) {
    let s = r.status().as_u16();
    (s, r.json().await.unwrap_or(Value::Null))
}

#[tokio::test]
async fn routage_en_tetes_redirection_et_limites() {
    let web = amont("web").await;
    let api = amont("api").await;
    let petit = Options {
        corps_max: 1000,
        websockets: false,
        ..Options::default()
    };
    let b = banc(
        &[
            route(1, APP, "", "web", web.adresse.port(), Options::default()),
            route(
                2,
                APP,
                "/api",
                "api",
                api.adresse.port(),
                Options::default(),
            ),
            route(3, AUTRE, "/seul", "web", web.adresse.port(), petit),
            route(4, AUTRE, "/arrete", "absent", 1, Options::default()),
        ],
        &[("web", "127.0.0.1"), ("api", "127.0.0.1")],
    )
    .await;
    let c = b.client();
    let (s, v) = json(
        c.get(b.url(APP, "/page?x=1"))
            .header("x-forwarded-for", "6.6.6.6")
            .header("x-forwarded-host", "pirate.test")
            .header("x-forwarded-proto", "http")
            .header("x-real-ip", "6.6.6.6")
            .header("forwarded", "for=6.6.6.6")
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(s, 200);
    assert_eq!(v["name"], "web");
    assert_eq!(v["path"], "/page?x=1");
    assert_eq!(v["xff"], "127.0.0.1");
    assert_eq!(v["proto"], "https");
    assert_eq!(v["xhost"], APP);
    assert_eq!(v["host"], format!("{APP}:{}", b.https.port()));
    assert_eq!(v["forwarded"], "");
    assert_eq!(v["real_ip"], "");
    for (chemin, nom) in [("/api", "api"), ("/api/v1", "api"), ("/apix", "web")] {
        let (s, v) = json(c.get(b.url(APP, chemin)).send().await.unwrap()).await;
        assert_eq!((s, v["name"].as_str().unwrap()), (200, nom), "{chemin}");
    }
    let r = c.get(b.url(AUTRE, "/")).send().await.unwrap();
    assert_eq!(r.status(), StatusCode::NOT_FOUND);
    let r = c.get(b.url(AUTRE, "/arrete")).send().await.unwrap();
    assert_eq!(r.status(), StatusCode::SERVICE_UNAVAILABLE);
    let r = c
        .post(b.url(AUTRE, "/seul"))
        .body(vec![b'x'; 2000])
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::PAYLOAD_TOO_LARGE);
    let (s, _) = json(
        c.post(b.url(AUTRE, "/seul"))
            .body(vec![b'x'; 500])
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(s, 200);
    let r = c
        .get(b.url(AUTRE, "/seul"))
        .header("connection", "upgrade")
        .header("upgrade", "websocket")
        .header("sec-websocket-version", "13")
        .header("sec-websocket-key", "dGhlIHNhbXBsZSBub25jZQ==")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::FORBIDDEN);

    let http = |chemin: &str| format!("http://{APP}:{}{chemin}", b.http.port());
    let r = c.get(http("/a/b?c=1")).send().await.unwrap();
    assert_eq!(r.status(), StatusCode::PERMANENT_REDIRECT);
    assert_eq!(r.headers()["location"], format!("https://{APP}/a/b?c=1"));
    let r = c.post(http("/")).body("x").send().await.unwrap();
    assert_eq!(r.status(), StatusCode::PERMANENT_REDIRECT);
    b.defis.poser("jeton-1", "jeton-1.empreinte");
    let r = c
        .get(http("/.well-known/acme-challenge/jeton-1"))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    assert_eq!(r.text().await.unwrap(), "jeton-1.empreinte");
    let r = c
        .get(http("/.well-known/acme-challenge/autre"))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn selection_du_certificat_par_sni() {
    let b = banc(&[], &[]).await;
    let attendus: Vec<Vec<u8>> = b
        .pems
        .iter()
        .map(|p| {
            rustls::pki_types::CertificateDer::from_pem_slice(p.as_bytes())
                .unwrap()
                .to_vec()
        })
        .collect();
    for (domaine, attendu) in [(APP, &attendus[0]), (AUTRE, &attendus[1])] {
        let tcp = tokio::net::TcpStream::connect(b.https).await.unwrap();
        let t = b
            .tls(&[])
            .connect(ServerName::try_from(domaine.to_string()).unwrap(), tcp)
            .await
            .unwrap();
        let (_, session) = t.get_ref();
        assert_eq!(
            session.peer_certificates().unwrap()[0].as_ref(),
            attendu.as_slice(),
            "{domaine}"
        );
    }
    let tcp = tokio::net::TcpStream::connect(b.https).await.unwrap();
    let refus = b
        .tls(&[])
        .connect(ServerName::try_from("inconnu.plbls.test").unwrap(), tcp)
        .await;
    assert!(refus.is_err());
}

#[tokio::test]
async fn http2_vers_les_clients() {
    let web = amont("web").await;
    let b = banc(
        &[route(
            1,
            APP,
            "",
            "web",
            web.adresse.port(),
            Options::default(),
        )],
        &[("web", "127.0.0.1")],
    )
    .await;
    let tcp = tokio::net::TcpStream::connect(b.https).await.unwrap();
    let t = b
        .tls(&[b"h2", b"http/1.1"])
        .connect(ServerName::try_from(APP).unwrap(), tcp)
        .await
        .unwrap();
    assert_eq!(t.get_ref().1.alpn_protocol(), Some(&b"h2"[..]));
    let (mut client, connexion) = h2::client::handshake(t).await.unwrap();
    tokio::spawn(connexion);
    let req = axum::http::Request::get(format!("https://{APP}/h2"))
        .body(())
        .unwrap();
    let (reponse, _) = client.send_request(req, true).unwrap();
    let reponse = reponse.await.unwrap();
    assert_eq!(reponse.status(), StatusCode::OK);
    let mut corps = reponse.into_body();
    let mut octets = vec![];
    while let Some(m) = corps.data().await {
        let m = m.unwrap();
        corps.flow_control().release_capacity(m.len()).unwrap();
        octets.extend_from_slice(&m);
    }
    let v: Value = serde_json::from_slice(&octets).unwrap();
    assert_eq!(v["name"], "web");
    assert_eq!(v["host"], APP);
    assert_eq!(v["xhost"], APP);
    assert_eq!(v["proto"], "https");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn bascule_atomique_sous_charge_sans_erreur() {
    let (bleu, vert) = paire_amonts().await;
    let port = bleu.adresse.port();
    let b = banc(
        &[route(1, APP, "", "web", port, Options::default())],
        &[("web", "127.0.0.1")],
    )
    .await;
    let c = b.client();
    let url = b.url(APP, "/charge");
    let fini = Arc::new(AtomicBool::new(false));
    let bascule = Arc::new(AtomicBool::new(false));
    let bleus = Arc::new(AtomicUsize::new(0));
    let verts = Arc::new(AtomicUsize::new(0));
    let mut taches = vec![];
    for _ in 0..8 {
        let (c, url, fini) = (c.clone(), url.clone(), fini.clone());
        let (bascule, bleus, verts) = (bascule.clone(), bleus.clone(), verts.clone());
        taches.push(tokio::spawn(async move {
            let mut vus = vec![];
            let (mut bleu_vu, mut vert_vu) = (false, false);
            while !fini.load(Ordering::SeqCst) {
                let apres_bascule = bascule.load(Ordering::SeqCst);
                match c.get(&url).send().await {
                    Ok(r) => {
                        let s = r.status().as_u16();
                        let v: Value = r.json().await.unwrap_or(Value::Null);
                        let nom = v["name"].as_str().unwrap_or("?").to_string();
                        if nom == "bleu" && !bleu_vu {
                            bleu_vu = true;
                            bleus.fetch_add(1, Ordering::SeqCst);
                        }
                        if nom == "vert" && apres_bascule && !vert_vu {
                            vert_vu = true;
                            verts.fetch_add(1, Ordering::SeqCst);
                        }
                        vus.push((s, nom, apres_bascule));
                    }
                    Err(e) => vus.push((0, e.to_string(), apres_bascule)),
                }
            }
            vus
        }));
    }
    let attendre = async |n: &AtomicUsize| {
        tokio::time::timeout(Duration::from_secs(30), async {
            while n.load(Ordering::SeqCst) < 8 {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("chaque client a reçu une réponse");
    };
    attendre(&bleus).await;
    let vert_ip: IpAddr = "127.0.0.2".parse().unwrap();
    assert_eq!(
        b.aiguilleur.basculer("web", vert_ip),
        Some("127.0.0.1".parse().unwrap())
    );
    bascule.store(true, Ordering::SeqCst);
    attendre(&verts).await;
    fini.store(true, Ordering::SeqCst);
    let mut tous = vec![];
    for t in taches {
        let vus = t.await.unwrap();
        assert!(
            vus.iter()
                .filter(|(_, _, apres)| *apres)
                .all(|(_, n, _)| n == "vert"),
            "une requête partie après la bascule a atteint l'ancienne cible"
        );
        tous.extend(vus.into_iter().map(|(s, n, _)| (s, n)));
    }
    let erreurs: Vec<_> = tous.iter().filter(|(s, _)| *s != 200).collect();
    assert!(
        erreurs.is_empty(),
        "{} erreurs : {:?}",
        erreurs.len(),
        &erreurs[..erreurs.len().min(5)]
    );
    assert!(tous.iter().any(|(_, n)| n == "bleu"));
    assert!(tous.iter().any(|(_, n)| n == "vert"));
    let drainage = b
        .aiguilleur
        .drainer("127.0.0.1".parse().unwrap(), Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(drainage.restantes, 0);
    drop((bleu, vert));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn drainage_suit_les_websockets_jusqu_au_delai() {
    let (bleu, vert) = paire_amonts().await;
    let b = banc(
        &[route(
            1,
            APP,
            "",
            "web",
            bleu.adresse.port(),
            Options::default(),
        )],
        &[("web", "127.0.0.1")],
    )
    .await;
    let echo = async |ws: &mut tokio_tungstenite::WebSocketStream<_>, m: &str| {
        ws.send(tokio_tungstenite::tungstenite::Message::text(m))
            .await
            .map_err(|e| e.to_string())?;
        match ws.next().await {
            Some(Ok(r)) => r
                .into_text()
                .map(|t| t.to_string())
                .map_err(|e| e.to_string()),
            Some(Err(e)) => Err(e.to_string()),
            None => Err("fermé".into()),
        }
    };
    let tcp = tokio::net::TcpStream::connect(b.https).await.unwrap();
    let t = b
        .tls(&[b"http/1.1"])
        .connect(ServerName::try_from(APP).unwrap(), tcp)
        .await
        .unwrap();
    let (mut ws, r) = tokio_tungstenite::client_async(format!("wss://{APP}/ws"), t)
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::SWITCHING_PROTOCOLS);
    assert_eq!(echo(&mut ws, "un").await.unwrap(), "bleu:un");
    tokio::time::timeout(Duration::from_secs(10), async {
        while b.aiguilleur.toutes_ouvertes().values().sum::<usize>() != 1 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("un seul jeton ouvert vers l'amont");
    let bleu_ip: IpAddr = "127.0.0.1".parse().unwrap();
    let vert_ip: IpAddr = "127.0.0.2".parse().unwrap();
    assert_eq!(b.aiguilleur.ouvertes(bleu_ip), 1);
    b.aiguilleur.basculer("web", vert_ip);
    let (s, v) = json(b.client().get(b.url(APP, "/")).send().await.unwrap()).await;
    assert_eq!((s, v["name"].as_str().unwrap()), (200, "vert"));
    let d = b
        .aiguilleur
        .drainer(bleu_ip, Duration::from_millis(600))
        .await
        .unwrap();
    assert_eq!(d.restantes, 1);
    assert!(d.attendu_ms >= 600, "{d:?}");
    assert_eq!(echo(&mut ws, "deux").await.unwrap(), "bleu:deux");
    let a = b.aiguilleur.clone();
    let attente = tokio::spawn(async move { a.drainer(bleu_ip, Duration::from_secs(20)).await });
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(!attente.is_finished());
    ws.close(None).await.unwrap();
    while ws.next().await.is_some() {}
    let d = tokio::time::timeout(Duration::from_secs(10), attente)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(d.restantes, 0);
    assert!(d.attendu_ms < 10_000);
    drop((bleu, vert));
}

async fn amont_101_immediat() -> Amont {
    let ecouteur = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let adresse = ecouteur.local_addr().unwrap();
    let tache = tokio::spawn(async move {
        while let Ok((mut tcp, _)) = ecouteur.accept().await {
            tokio::spawn(async move {
                use tokio::io::{AsyncReadExt, AsyncWriteExt};
                let mut lu = vec![];
                let mut tampon = [0u8; 4096];
                while !lu.windows(4).any(|f| f == b"\r\n\r\n") {
                    let n = tcp.read(&mut tampon).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    lu.extend_from_slice(&tampon[..n]);
                }
                let cle = String::from_utf8_lossy(&lu)
                    .lines()
                    .find_map(|l| {
                        let (nom, valeur) = l.split_once(':')?;
                        nom.eq_ignore_ascii_case("sec-websocket-key")
                            .then(|| valeur.trim().to_string())
                    })
                    .unwrap();
                let accepte =
                    tokio_tungstenite::tungstenite::handshake::derive_accept_key(cle.as_bytes());
                let reponse = format!(
                    "HTTP/1.1 101 Switching Protocols\r\nconnection: upgrade\r\nupgrade: websocket\r\nsec-websocket-accept: {accepte}\r\n\r\n"
                );
                if tcp.write_all(reponse.as_bytes()).await.is_err() {
                    return;
                }
                let mut ws = tokio_tungstenite::WebSocketStream::from_raw_socket(
                    tcp,
                    tokio_tungstenite::tungstenite::protocol::Role::Server,
                    None,
                )
                .await;
                while let Some(Ok(m)) = ws.next().await {
                    if m.is_text() && ws.send(m).await.is_err() {
                        return;
                    }
                }
            });
        }
    });
    Amont { adresse, tache }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn websocket_garde_ouvert_quand_l_amont_repond_101_tout_de_suite() {
    let amont = amont_101_immediat().await;
    let b = Arc::new(
        banc(
            &[route(
                1,
                APP,
                "",
                "ws",
                amont.adresse.port(),
                Options::default(),
            )],
            &[("ws", "127.0.0.1")],
        )
        .await,
    );
    let mut taches = vec![];
    for i in 0..64 {
        let b = b.clone();
        taches.push(tokio::spawn(async move {
            let tcp = tokio::net::TcpStream::connect(b.https).await.unwrap();
            let t = b
                .tls(&[b"http/1.1"])
                .connect(ServerName::try_from(APP).unwrap(), tcp)
                .await
                .unwrap();
            let (mut ws, r) = tokio_tungstenite::client_async(format!("wss://{APP}/ws"), t)
                .await
                .map_err(|e| e.to_string())?;
            assert_eq!(r.status(), StatusCode::SWITCHING_PROTOCOLS);
            for n in 0..3 {
                let m = format!("{i}-{n}");
                ws.send(tokio_tungstenite::tungstenite::Message::text(m.clone()))
                    .await
                    .map_err(|e| e.to_string())?;
                match ws.next().await {
                    Some(Ok(r)) if r.to_text().ok() == Some(m.as_str()) => {}
                    autre => return Err(format!("{m} : {autre:?}")),
                }
            }
            Ok::<_, String>(())
        }));
    }
    let mut erreurs = vec![];
    for t in taches {
        if let Err(e) = t.await.unwrap() {
            erreurs.push(e);
        }
    }
    assert!(
        erreurs.is_empty(),
        "{} échecs : {:?}",
        erreurs.len(),
        &erreurs[..erreurs.len().min(3)]
    );
    drop(amont);
}

#[tokio::test]
async fn corps_en_flux_limite_et_amont_en_echec() {
    let web = amont("web").await;
    let petit = Options {
        corps_max: 1000,
        ..Options::default()
    };
    let presse = Options {
        delai_connexion_s: 1,
        delai_lecture_s: 1,
        ..Options::default()
    };
    let ferme = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port_ferme = ferme.local_addr().unwrap().port();
    drop(ferme);
    let b = banc(
        &[
            route(1, APP, "", "web", web.adresse.port(), petit),
            route(2, AUTRE, "", "web", web.adresse.port(), presse),
            route(3, AUTRE, "/ferme", "web", port_ferme, Options::default()),
        ],
        &[("web", "127.0.0.1")],
    )
    .await;
    let tcp = tokio::net::TcpStream::connect(b.https).await.unwrap();
    let t = b
        .tls(&[b"h2"])
        .connect(ServerName::try_from(APP).unwrap(), tcp)
        .await
        .unwrap();
    let (mut client, connexion) = h2::client::handshake(t).await.unwrap();
    tokio::spawn(connexion);
    let envoyer = async |client: &mut h2::client::SendRequest<axum::body::Bytes>, taille: usize| {
        let req = axum::http::Request::post(format!("https://{APP}/corps"))
            .body(())
            .unwrap();
        let (reponse, mut flux) = client
            .clone()
            .ready()
            .await
            .unwrap()
            .send_request(req, false)
            .unwrap();
        for _ in 0..taille / 250 {
            flux.reserve_capacity(250);
            flux.send_data(axum::body::Bytes::from(vec![b'x'; 250]), false)
                .ok();
        }
        flux.send_data(axum::body::Bytes::new(), true).ok();
        reponse.await.unwrap().status()
    };
    assert_eq!(envoyer(&mut client, 750).await, StatusCode::OK);
    assert_eq!(
        envoyer(&mut client, 2000).await,
        StatusCode::PAYLOAD_TOO_LARGE
    );
    let tcp = tokio::net::TcpStream::connect(b.https).await.unwrap();
    let t = b
        .tls(&[b"h2"])
        .connect(ServerName::try_from(AUTRE).unwrap(), tcp)
        .await
        .unwrap();
    let (lent, connexion) = h2::client::handshake(t).await.unwrap();
    tokio::spawn(connexion);
    let req = axum::http::Request::post(format!("https://{AUTRE}/corps"))
        .body(())
        .unwrap();
    let (reponse, mut flux) = lent
        .ready()
        .await
        .unwrap()
        .send_request(req, false)
        .unwrap();
    for _ in 0..6 {
        flux.reserve_capacity(100);
        flux.send_data(axum::body::Bytes::from(vec![b'x'; 100]), false)
            .unwrap();
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    flux.send_data(axum::body::Bytes::new(), true).unwrap();
    let reponse = reponse.await.unwrap();
    assert_eq!(reponse.status(), StatusCode::OK, "envoi lent mais actif");
    let c = b.client();
    let debut = std::time::Instant::now();
    let r = c.get(b.url(AUTRE, "/lent")).send().await.unwrap();
    assert_eq!(r.status(), StatusCode::GATEWAY_TIMEOUT);
    assert!(debut.elapsed() < Duration::from_secs(4));
    let r = c.get(b.url(AUTRE, "/ferme")).send().await.unwrap();
    assert_eq!(r.status(), StatusCode::BAD_GATEWAY);
    assert!(b.aiguilleur.toutes_ouvertes().is_empty());
}

fn service(nom: &str) -> Value {
    json!({
        "name": nom,
        "image": "ghcr.io/plblsfr/web",
        "tag": "1.0.0",
        "networks": ["plbls"],
        "strategy": "bleu-vert",
    })
}

#[tokio::test]
async fn routes_par_l_api_journalisees() {
    let e = env_avec(|_| {}).await;
    let r = e.post("admin", "/services", service("web")).await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    let corps = json!({"domain": "Estompe.plbls.fr", "service": "web", "port": 8080});
    let r = e.post("admin", "/routes", corps.clone()).await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    let v = r.json();
    let id = v["id"].as_i64().unwrap();
    assert_eq!(v["domain"], "estompe.plbls.fr");
    assert_eq!(v["path_prefix"], "");
    assert_eq!(v["max_body_bytes"], 10 * 1024 * 1024);
    assert_eq!(v["websockets"], true);
    assert_eq!(v["target"], Value::Null);
    assert_eq!(v["proxy_reloaded"], false);
    let r = e.post("admin", "/routes", corps).await;
    assert_eq!(r.statut, StatusCode::CONFLICT);
    assert_eq!(r.json()["error"], "route_conflict");
    for (faux, code) in [
        (
            json!({"domain": "a.fr", "service": "absent", "port": 80}),
            404,
        ),
        (
            json!({"domain": "*.a.fr", "service": "web", "port": 80}),
            400,
        ),
        (json!({"domain": "a.fr", "service": "web", "port": 0}), 400),
        (
            json!({"domain": "a.fr", "service": "web", "port": 80, "tls": 1}),
            400,
        ),
        (
            json!({"domain": "a.fr", "service": "web", "port": 80, "path_prefix": "api"}),
            400,
        ),
    ] {
        let r = e.post("admin", "/routes", faux.clone()).await;
        assert_eq!(r.statut.as_u16(), code, "{faux} : {}", r.texte());
    }
    let r = e
        .appel(
            "admin",
            "PUT",
            &format!("/routes/{id}"),
            Some(json!({
                "domain": "estompe.plbls.fr", "path_prefix": "/api", "service": "web",
                "port": 9000, "read_timeout_s": 120, "websockets": false,
            })),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(r.json()["port"], 9000);
    let r = e.get("lecteur", "/routes").await;
    assert_eq!(r.statut, StatusCode::OK);
    let routes = r.json()["routes"].clone();
    assert_eq!(routes.as_array().unwrap().len(), 1);
    assert_eq!(routes[0]["path_prefix"], "/api");
    assert_eq!(routes[0]["read_timeout_s"], 120);
    assert_eq!(routes[0]["websockets"], false);
    let r = e.post("operateur", "/services/web/start", json!({})).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let r = e.get("lecteur", &format!("/routes/{id}")).await;
    let cible = r.json()["target"].as_str().unwrap().to_string();
    assert!(cible.starts_with("172.18.0."), "{cible}");
    assert_eq!(
        e.get("lecteur", "/routes/999").await.statut,
        StatusCode::NOT_FOUND
    );
    let r = e.delete("admin", &format!("/routes/{id}")).await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT);
    assert_eq!(
        e.delete("admin", &format!("/routes/{id}")).await.statut,
        StatusCode::NOT_FOUND
    );
    let journal = e.get("lecteur", "/audit?limit=100").await.json();
    let actions: Vec<(String, String)> = journal["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x["action"].as_str().unwrap().starts_with("route."))
        .map(|x| {
            (
                x["action"].as_str().unwrap().to_string(),
                x["result"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert!(actions.contains(&("route.create".into(), "ok".into())));
    assert!(actions.contains(&("route.create".into(), "failed".into())));
    assert!(actions.contains(&("route.update".into(), "ok".into())));
    assert!(actions.contains(&("route.delete".into(), "ok".into())));
    let r = e
        .post(
            "admin",
            "/routes",
            json!({"domain": "b.plbls.fr", "service": "web", "port": 80}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED);
    e.post("operateur", "/services/web/stop", json!({})).await;
    let r = e.delete("admin", "/services/web").await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT, "{}", r.texte());
    assert_eq!(
        e.get("lecteur", "/routes").await.json()["routes"],
        json!([])
    );
}

#[tokio::test]
async fn basculer_et_drainer_par_la_socket_de_controle() {
    let d = tempfile::tempdir().unwrap();
    let socket = d.path().join("controle.sock");
    let s2 = socket.clone();
    let e = env_avec(move |c| c.socket_proxy = s2).await;
    let aiguilleur = Aiguilleur::new(TableRoutage::default());
    let rechargeur = Arc::new(Rechargeur::new(
        e.state.base().clone(),
        aiguilleur.clone(),
        None,
    ));
    let _ecoute = controle::ecouter(&socket, rechargeur).unwrap();
    assert_eq!(
        e.post("admin", "/services", service("web")).await.statut,
        StatusCode::CREATED
    );
    let r = e
        .post(
            "admin",
            "/routes",
            json!({"domain": "web.plbls.fr", "service": "web", "port": 80}),
        )
        .await;
    assert_eq!(r.json()["proxy_reloaded"], true);
    assert_eq!(aiguilleur.table().routes(), 1);
    let ancienne: IpAddr = "172.18.0.10".parse().unwrap();
    let nouvelle: IpAddr = "172.18.0.11".parse().unwrap();
    cibles::basculer(&e.state, "web", ancienne).await.unwrap();
    assert_eq!(aiguilleur.table().cible("web"), Some(ancienne));
    let refus = cibles::drainer(&e.state, ancienne, Duration::from_millis(10))
        .await
        .unwrap_err();
    assert_eq!(refus.code, "proxy_refused");
    cibles::basculer(&e.state, "web", nouvelle).await.unwrap();
    assert_eq!(aiguilleur.table().cible("web"), Some(nouvelle));
    let d = cibles::drainer(&e.state, ancienne, Duration::from_secs(1))
        .await
        .unwrap();
    assert_eq!(d.restantes, 0);
    let erreur = cibles::basculer(&e.state, "absent", nouvelle)
        .await
        .unwrap_err();
    assert_eq!(erreur.code, "not_found");
    let r = e.get("lecteur", "/routes").await.json();
    assert_eq!(r["routes"][0]["target"], "172.18.0.11");
}

#[tokio::test]
async fn version_et_redemarrage_par_la_socket_de_controle() {
    use super::controle::Aiguillage;
    let d = tempfile::tempdir().unwrap();
    let socket = d.path().join("controle.sock");
    let e = env_avec(|_| {}).await;
    let rechargeur = Arc::new(Rechargeur::new(
        e.state.base().clone(),
        Aiguilleur::new(TableRoutage::default()),
        None,
    ));
    let redemarrage = rechargeur.redemarrage();
    let _ecoute = controle::ecouter(&socket, rechargeur).unwrap();
    let client = controle::ClientProxy::new(&socket);
    assert_eq!(client.version().await.unwrap(), env!("CARGO_PKG_VERSION"));
    let attente = tokio::spawn(async move { redemarrage.notified().await });
    client.redemarrer().await.unwrap();
    tokio::time::timeout(Duration::from_secs(5), attente)
        .await
        .expect("redémarrage signalé")
        .unwrap();
}
