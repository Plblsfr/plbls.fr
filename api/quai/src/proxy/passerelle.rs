use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    pin::Pin,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    task::{Context, Poll},
    time::Duration,
};

use http_body_util::{BodyExt, Empty, Full, combinators::BoxBody};
use hyper::{
    HeaderMap, Request, Response, StatusCode, Uri, Version,
    body::{Body, Bytes, Frame, Incoming, SizeHint},
    header::{self, HeaderName, HeaderValue},
    http::request,
};
use hyper_util::{
    client::legacy::{Client, connect::HttpConnector},
    rt::{TokioExecutor, TokioIo, TokioTimer},
};
use tokio::{
    io::{AsyncRead, AsyncWrite, AsyncWriteExt},
    time::{Instant, Sleep},
};
use tokio_util::task::TaskTracker;

use super::{
    acme::{DefisHttp, PREFIXE_DEFI},
    aiguilleur::{Aiguilleur, Jeton, Prise},
    table::normaliser_hote,
};

pub const EN_TETES_RETIRES: [&str; 6] = [
    "x-forwarded-for",
    "x-forwarded-proto",
    "x-forwarded-host",
    "x-forwarded-port",
    "x-real-ip",
    "forwarded",
];

const SAUT: [HeaderName; 9] = [
    header::CONNECTION,
    HeaderName::from_static("keep-alive"),
    HeaderName::from_static("proxy-connection"),
    header::PROXY_AUTHENTICATE,
    header::PROXY_AUTHORIZATION,
    header::TE,
    header::TRAILER,
    header::TRANSFER_ENCODING,
    header::UPGRADE,
];

const INACTIVITE_POOL: Duration = Duration::from_secs(60);

pub type ErreurCorps = Box<dyn std::error::Error + Send + Sync>;
pub type Corps = BoxBody<Bytes, ErreurCorps>;

type ClientAmont = Client<HttpConnector, Corps>;

#[derive(Clone)]
pub struct Connexion {
    pub client: SocketAddr,
    pub tls: bool,
    pub taches: TaskTracker,
}

pub struct Passerelle {
    aiguilleur: Arc<Aiguilleur>,
    defis: DefisHttp,
    clients: Mutex<HashMap<u32, ClientAmont>>,
}

pub struct Surveille<B> {
    interieur: B,
    delai: Option<Duration>,
    minuterie: Option<Pin<Box<Sleep>>>,
    limite: Option<(u64, Arc<AtomicBool>)>,
    activite: Option<Arc<Mutex<Instant>>>,
    recu: u64,
    _jeton: Option<Jeton>,
}

impl<B> Surveille<B> {
    fn new(interieur: B, delai: Option<Duration>, jeton: Option<Jeton>) -> Self {
        Self {
            interieur,
            delai,
            minuterie: delai.map(|d| Box::pin(tokio::time::sleep(d))),
            limite: None,
            activite: None,
            recu: 0,
            _jeton: jeton,
        }
    }

    fn limiter(mut self, max: u64, depasse: Arc<AtomicBool>) -> Self {
        self.limite = Some((max, depasse));
        self
    }

    fn signaler(mut self, activite: Arc<Mutex<Instant>>) -> Self {
        self.activite = Some(activite);
        self
    }
}

impl<B> Body for Surveille<B>
where
    B: Body<Data = Bytes> + Unpin,
    B::Error: Into<ErreurCorps>,
{
    type Data = Bytes;
    type Error = ErreurCorps;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, ErreurCorps>>> {
        let s = &mut *self;
        match Pin::new(&mut s.interieur).poll_frame(cx) {
            Poll::Ready(Some(Ok(f))) => {
                if let (Some(d), Some((max, depasse))) = (f.data_ref(), &s.limite) {
                    s.recu += d.len() as u64;
                    if s.recu > *max {
                        depasse.store(true, Ordering::SeqCst);
                        return Poll::Ready(Some(Err(format!(
                            "corps de requête au-delà de {max} octets"
                        )
                        .into())));
                    }
                }
                if let (Some(d), Some(m)) = (s.delai, s.minuterie.as_mut()) {
                    m.as_mut().reset(Instant::now() + d);
                }
                if let Some(a) = &s.activite {
                    *a.lock().unwrap() = Instant::now();
                }
                Poll::Ready(Some(Ok(f)))
            }
            Poll::Ready(Some(Err(e))) => Poll::Ready(Some(Err(e.into()))),
            Poll::Ready(None) => Poll::Ready(None),
            Poll::Pending => {
                if s.minuterie
                    .as_mut()
                    .is_some_and(|m| m.as_mut().poll(cx).is_ready())
                {
                    Poll::Ready(Some(Err("délai de lecture dépassé".into())))
                } else {
                    Poll::Pending
                }
            }
        }
    }

    fn is_end_stream(&self) -> bool {
        self.interieur.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.interieur.size_hint()
    }
}

fn vide() -> Corps {
    Empty::new().map_err(|n| match n {}).boxed()
}

fn repondre(
    version: Version,
    statut: StatusCode,
    entetes: &[(HeaderName, String)],
    corps: &str,
) -> Response<Corps> {
    let mut r = Response::new(
        Full::new(Bytes::copy_from_slice(corps.as_bytes()))
            .map_err(|n| match n {})
            .boxed(),
    );
    *r.status_mut() = statut;
    let h = r.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if version < Version::HTTP_2 {
        h.insert(header::CONNECTION, HeaderValue::from_static("close"));
    }
    for (k, v) in entetes {
        if let Ok(v) = HeaderValue::from_str(v) {
            h.insert(k.clone(), v);
        }
    }
    r
}

fn hote<B>(req: &Request<B>) -> Option<String> {
    let brut = req
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .map(str::to_string)
        .or_else(|| req.uri().authority().map(|a| a.to_string()))?;
    let h = normaliser_hote(&brut);
    (!h.is_empty()
        && h.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '[' | ']' | ':')))
    .then_some(h)
}

fn est_upgrade<B>(req: &Request<B>) -> bool {
    req.version() == Version::HTTP_11 && req.headers().contains_key(header::UPGRADE)
}

pub fn retirer_saut(h: &mut HeaderMap, upgrade: bool) {
    let nommes: Vec<HeaderName> = h
        .get_all(header::CONNECTION)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .filter_map(|n| HeaderName::from_bytes(n.trim().as_bytes()).ok())
        .collect();
    for n in nommes.into_iter().chain(SAUT) {
        if !(upgrade && n == header::UPGRADE) {
            h.remove(n);
        }
    }
    if upgrade {
        h.insert(header::CONNECTION, HeaderValue::from_static("upgrade"));
    }
}

fn requete_amont(
    p: request::Parts,
    corps: Corps,
    cible: SocketAddr,
    hote: &str,
    client: IpAddr,
    websocket: bool,
) -> Result<Request<Corps>, hyper::http::Error> {
    let uri = Uri::builder()
        .scheme("http")
        .authority(cible.to_string())
        .path_and_query(p.uri.path_and_query().map_or("/", |x| x.as_str()))
        .build()?;
    let mut h = p.headers;
    retirer_saut(&mut h, websocket);
    for nom in EN_TETES_RETIRES {
        h.remove(nom);
    }
    let cookies: Vec<&str> = h
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .collect();
    if cookies.len() > 1 {
        let c = HeaderValue::from_str(&cookies.join("; "))?;
        h.insert(header::COOKIE, c);
    }
    h.insert(
        "x-forwarded-for",
        HeaderValue::from_str(&client.to_string())?,
    );
    h.insert("x-forwarded-proto", HeaderValue::from_static("https"));
    h.insert("x-forwarded-host", HeaderValue::from_str(hote)?);
    if !h.contains_key(header::HOST) {
        h.insert(header::HOST, HeaderValue::from_str(hote)?);
    }
    let mut r = Request::builder()
        .method(p.method)
        .uri(uri)
        .version(Version::HTTP_11)
        .body(corps)?;
    *r.headers_mut() = h;
    Ok(r)
}

async fn tunnel<A, B>(a: A, b: B)
where
    A: AsyncRead + AsyncWrite + Unpin,
    B: AsyncRead + AsyncWrite + Unpin,
{
    let (mut a_lu, mut a_ecrit) = tokio::io::split(a);
    let (mut b_lu, mut b_ecrit) = tokio::io::split(b);
    tokio::select! {
        _ = tokio::io::copy(&mut a_lu, &mut b_ecrit) => {},
        _ = tokio::io::copy(&mut b_lu, &mut a_ecrit) => {},
    }
    a_ecrit.shutdown().await.ok();
    b_ecrit.shutdown().await.ok();
}

impl Passerelle {
    pub fn new(aiguilleur: Arc<Aiguilleur>, defis: DefisHttp) -> Self {
        Self {
            aiguilleur,
            defis,
            clients: Mutex::default(),
        }
    }

    fn client(&self, delai_connexion_s: u32) -> ClientAmont {
        self.clients
            .lock()
            .unwrap()
            .entry(delai_connexion_s)
            .or_insert_with(|| {
                let mut c = HttpConnector::new();
                c.set_nodelay(true);
                c.set_connect_timeout(Some(Duration::from_secs(delai_connexion_s.into())));
                Client::builder(TokioExecutor::new())
                    .pool_timer(TokioTimer::new())
                    .pool_idle_timeout(INACTIVITE_POOL)
                    .build(c)
            })
            .clone()
    }

    fn en_clair(&self, req: &Request<Incoming>) -> Response<Corps> {
        let v = req.version();
        let chemin = req.uri().path();
        if chemin.starts_with(PREFIXE_DEFI) {
            return match self.defis.reponse(chemin) {
                Some(r) => repondre(v, StatusCode::OK, &[], &r),
                None => repondre(v, StatusCode::NOT_FOUND, &[], "défi inconnu\n"),
            };
        }
        let Some(h) = hote(req) else {
            return repondre(
                v,
                StatusCode::BAD_REQUEST,
                &[],
                "en-tête Host absent ou invalide\n",
            );
        };
        let suite = req.uri().path_and_query().map_or("/", |p| p.as_str());
        repondre(
            v,
            StatusCode::PERMANENT_REDIRECT,
            &[(header::LOCATION, format!("https://{h}{suite}"))],
            "",
        )
    }

    pub async fn traiter(&self, mut req: Request<Incoming>, c: &Connexion) -> Response<Corps> {
        if !c.tls {
            return self.en_clair(&req);
        }
        let v = req.version();
        let Some(h) = hote(&req) else {
            return repondre(
                v,
                StatusCode::BAD_REQUEST,
                &[],
                "en-tête Host absent ou invalide\n",
            );
        };
        let (entree, cible, jeton) = match self.aiguilleur.prendre(&h, req.uri().path()) {
            Prise::Aucune => return repondre(v, StatusCode::NOT_FOUND, &[], "aucune route\n"),
            Prise::SansCible(e) => {
                tracing::warn!("route {} : service {} sans cible", e.route, e.service);
                return repondre(
                    v,
                    StatusCode::SERVICE_UNAVAILABLE,
                    &[],
                    "service indisponible\n",
                );
            }
            Prise::Cible(e, c, j) => (e, c, j),
        };
        let o = &entree.options;
        let websocket = est_upgrade(&req);
        if websocket && !o.websockets {
            return repondre(
                v,
                StatusCode::FORBIDDEN,
                &[],
                "websockets refusés sur cette route\n",
            );
        }
        let annonce = req
            .headers()
            .get(header::CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok());
        if annonce.is_some_and(|n| n > o.corps_max) {
            return repondre(
                v,
                StatusCode::PAYLOAD_TOO_LARGE,
                &[],
                "corps de requête trop gros\n",
            );
        }
        let lecture = Duration::from_secs(o.delai_lecture_s.into());
        let surclassement = websocket.then(|| hyper::upgrade::on(&mut req));
        let depasse = Arc::new(AtomicBool::new(false));
        let activite = Arc::new(Mutex::new(Instant::now()));
        let (parties, corps) = req.into_parts();
        let corps = if websocket {
            vide()
        } else {
            Surveille::new(corps, Some(lecture), None)
                .limiter(o.corps_max, depasse.clone())
                .signaler(activite.clone())
                .boxed()
        };
        let requete = match requete_amont(parties, corps, cible, &h, c.client.ip(), websocket) {
            Ok(r) => r,
            Err(e) => {
                tracing::debug!("requête amont : {e}");
                return repondre(v, StatusCode::BAD_REQUEST, &[], "requête invalide\n");
            }
        };
        let marge =
            Duration::from_secs(u64::from(o.delai_connexion_s) + u64::from(o.delai_lecture_s));
        let envoi = self.client(o.delai_connexion_s).request(requete);
        tokio::pin!(envoi);
        let resultat = loop {
            let echeance = *activite.lock().unwrap() + marge;
            match tokio::time::timeout_at(echeance, envoi.as_mut()).await {
                Ok(r) => break Ok(r),
                Err(_) if *activite.lock().unwrap() + marge > Instant::now() => {}
                Err(e) => break Err(e),
            }
        };
        let mut reponse = match resultat {
            Ok(Ok(r)) => r,
            Ok(Err(_)) if depasse.load(Ordering::SeqCst) => {
                return repondre(
                    v,
                    StatusCode::PAYLOAD_TOO_LARGE,
                    &[],
                    "corps de requête trop gros\n",
                );
            }
            Ok(Err(e)) => {
                tracing::warn!("route {} vers {cible} : {e}", entree.route);
                return repondre(v, StatusCode::BAD_GATEWAY, &[], "amont injoignable\n");
            }
            Err(_) => {
                tracing::warn!("route {} vers {cible} : délai dépassé", entree.route);
                return repondre(v, StatusCode::GATEWAY_TIMEOUT, &[], "amont trop lent\n");
            }
        };
        if let Some(client_surclasse) = surclassement
            && reponse.status() == StatusCode::SWITCHING_PROTOCOLS
        {
            let amont_surclasse = hyper::upgrade::on(&mut reponse);
            c.taches.spawn(async move {
                let _jeton = jeton;
                match tokio::try_join!(amont_surclasse, client_surclasse) {
                    Ok((a, b)) => tunnel(TokioIo::new(a), TokioIo::new(b)).await,
                    Err(e) => tracing::debug!("surclassement : {e}"),
                }
            });
            let (mut p, _) = reponse.into_parts();
            retirer_saut(&mut p.headers, true);
            return Response::from_parts(p, vide());
        }
        let (mut p, corps) = reponse.into_parts();
        retirer_saut(&mut p.headers, false);
        Response::from_parts(p, Surveille::new(corps, Some(lecture), Some(jeton)).boxed())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn en_tetes_de_saut_retires() {
        let mut h = HeaderMap::new();
        h.insert(
            header::CONNECTION,
            HeaderValue::from_static("keep-alive, X-Prive, Upgrade"),
        );
        h.insert("x-prive", HeaderValue::from_static("1"));
        h.insert("keep-alive", HeaderValue::from_static("timeout=5"));
        h.insert(
            header::TRANSFER_ENCODING,
            HeaderValue::from_static("chunked"),
        );
        h.insert(header::TE, HeaderValue::from_static("trailers"));
        h.insert(header::UPGRADE, HeaderValue::from_static("websocket"));
        h.insert("x-garde", HeaderValue::from_static("1"));
        let mut sans = h.clone();
        retirer_saut(&mut sans, false);
        assert_eq!(sans.len(), 1);
        assert!(sans.contains_key("x-garde"));
        retirer_saut(&mut h, true);
        assert_eq!(h.len(), 3);
        assert_eq!(h[header::CONNECTION], "upgrade");
        assert_eq!(h[header::UPGRADE], "websocket");
    }

    #[test]
    fn requete_amont_reecrite() {
        let req = Request::builder()
            .method("POST")
            .uri("https://app.plbls.fr/a/b?c=1")
            .version(Version::HTTP_2)
            .header(header::COOKIE, "a=1")
            .header(header::COOKIE, "b=2")
            .header("x-real-ip", "6.6.6.6")
            .header("x-forwarded-for", "6.6.6.6")
            .body(())
            .unwrap();
        let (p, ()) = req.into_parts();
        let r = requete_amont(
            p,
            vide(),
            "10.0.0.1:8080".parse().unwrap(),
            "app.plbls.fr",
            "192.0.2.1".parse().unwrap(),
            false,
        )
        .unwrap();
        assert_eq!(r.uri(), "http://10.0.0.1:8080/a/b?c=1");
        assert_eq!(r.version(), Version::HTTP_11);
        assert_eq!(r.method(), "POST");
        let h = r.headers();
        assert_eq!(h[header::HOST], "app.plbls.fr");
        assert_eq!(h[header::COOKIE], "a=1; b=2");
        assert_eq!(h.get_all(header::COOKIE).iter().count(), 1);
        assert_eq!(h["x-forwarded-for"], "192.0.2.1");
        assert_eq!(h["x-forwarded-proto"], "https");
        assert_eq!(h["x-forwarded-host"], "app.plbls.fr");
        assert!(!h.contains_key("x-real-ip"));
    }
}
