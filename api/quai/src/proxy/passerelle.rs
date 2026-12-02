use std::{net::SocketAddr, sync::Arc, time::Duration};

use async_trait::async_trait;
use axum::body::Bytes;
use pingora::{
    Error, ErrorType, Result,
    http::{RequestHeader, ResponseHeader},
    prelude::HttpPeer,
    proxy::{ProxyHttp, Session},
};

use super::{
    acme::{DefisHttp, PREFIXE_DEFI},
    aiguilleur::{Aiguilleur, Jeton, Prise},
    table::{Entree, normaliser_hote},
};

pub const EN_TETES_RETIRES: [&str; 6] = [
    "x-forwarded-for",
    "x-forwarded-proto",
    "x-forwarded-host",
    "x-forwarded-port",
    "x-real-ip",
    "forwarded",
];

pub struct Passerelle {
    pub aiguilleur: Arc<Aiguilleur>,
    pub defis: DefisHttp,
}

#[derive(Default)]
pub struct Contexte {
    entree: Option<Arc<Entree>>,
    cible: Option<SocketAddr>,
    jeton: Option<Jeton>,
    hote: String,
    recu: u64,
    websocket: bool,
}

fn hote(session: &Session) -> Option<String> {
    let brut = session
        .req_header()
        .headers
        .get("host")
        .and_then(|h| h.to_str().ok())
        .map(str::to_string)
        .or_else(|| session.req_header().uri.authority().map(|a| a.to_string()))?;
    let h = normaliser_hote(&brut);
    (!h.is_empty()
        && h.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '[' | ']' | ':')))
    .then_some(h)
}

fn est_tls(session: &Session) -> bool {
    session.digest().is_some_and(|d| d.ssl_digest.is_some())
}

async fn repondre(
    session: &mut Session,
    statut: u16,
    entetes: &[(&'static str, String)],
    corps: &str,
) -> Result<bool> {
    let mut r = ResponseHeader::build(statut, Some(entetes.len() + 3))?;
    r.insert_header("content-type", "text/plain; charset=utf-8")?;
    r.insert_header("content-length", corps.len().to_string())?;
    r.insert_header("cache-control", "no-store")?;
    for (k, v) in entetes {
        r.insert_header(*k, v.as_str())?;
    }
    session.set_keepalive(None);
    session
        .write_response_header(Box::new(r), corps.is_empty())
        .await?;
    if !corps.is_empty() {
        session
            .write_response_body(Some(Bytes::copy_from_slice(corps.as_bytes())), true)
            .await?;
    }
    Ok(true)
}

fn trop_gros(limite: u64) -> Box<Error> {
    Error::explain(
        ErrorType::HTTPStatus(413),
        format!("corps de requête au-delà de {limite} octets"),
    )
}

#[async_trait]
impl ProxyHttp for Passerelle {
    type CTX = Contexte;

    fn new_ctx(&self) -> Self::CTX {
        Contexte::default()
    }

    async fn request_filter(&self, session: &mut Session, ctx: &mut Self::CTX) -> Result<bool> {
        let chemin = session.req_header().uri.path().to_string();
        if !est_tls(session) {
            if chemin.starts_with(PREFIXE_DEFI) {
                return match self.defis.reponse(&chemin) {
                    Some(r) => repondre(session, 200, &[], &r).await,
                    None => repondre(session, 404, &[], "défi inconnu\n").await,
                };
            }
            let Some(h) = hote(session) else {
                return repondre(session, 400, &[], "en-tête Host absent ou invalide\n").await;
            };
            let suite = session
                .req_header()
                .uri
                .path_and_query()
                .map_or("/", |p| p.as_str())
                .to_string();
            return repondre(
                session,
                308,
                &[("location", format!("https://{h}{suite}"))],
                "",
            )
            .await;
        }
        let Some(h) = hote(session) else {
            return repondre(session, 400, &[], "en-tête Host absent ou invalide\n").await;
        };
        let (entree, cible, jeton) = match self.aiguilleur.prendre(&h, &chemin) {
            Prise::Aucune => return repondre(session, 404, &[], "aucune route\n").await,
            Prise::SansCible(e) => {
                tracing::warn!("route {} : service {} sans cible", e.route, e.service);
                return repondre(session, 503, &[], "service indisponible\n").await;
            }
            Prise::Cible(e, c, j) => (e, c, j),
        };
        ctx.websocket = session.is_upgrade_req();
        if ctx.websocket && !entree.options.websockets {
            return repondre(session, 403, &[], "websockets refusés sur cette route\n").await;
        }
        let annonce = session
            .req_header()
            .headers
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok());
        if annonce.is_some_and(|n| n > entree.options.corps_max) {
            return repondre(session, 413, &[], "corps de requête trop gros\n").await;
        }
        ctx.hote = h;
        ctx.entree = Some(entree);
        ctx.cible = Some(cible);
        ctx.jeton = Some(jeton);
        Ok(false)
    }

    async fn request_body_filter(
        &self,
        _session: &mut Session,
        corps: &mut Option<Bytes>,
        _fin: bool,
        ctx: &mut Self::CTX,
    ) -> Result<()> {
        if let (Some(c), Some(e)) = (corps.as_ref(), ctx.entree.as_ref())
            && !ctx.websocket
        {
            ctx.recu += c.len() as u64;
            if ctx.recu > e.options.corps_max {
                return Err(trop_gros(e.options.corps_max));
            }
        }
        Ok(())
    }

    async fn upstream_peer(
        &self,
        _session: &mut Session,
        ctx: &mut Self::CTX,
    ) -> Result<Box<HttpPeer>> {
        let (Some(cible), Some(e)) = (ctx.cible, ctx.entree.as_ref()) else {
            return Err(Error::explain(
                ErrorType::InternalError,
                "route non résolue",
            ));
        };
        let mut pair = HttpPeer::new(cible, false, String::new());
        let o = &e.options;
        pair.options.connection_timeout = Some(Duration::from_secs(o.delai_connexion_s.into()));
        pair.options.total_connection_timeout =
            Some(Duration::from_secs(o.delai_connexion_s.into()));
        if !ctx.websocket {
            pair.options.read_timeout = Some(Duration::from_secs(o.delai_lecture_s.into()));
            pair.options.write_timeout = Some(Duration::from_secs(o.delai_lecture_s.into()));
        }
        Ok(Box::new(pair))
    }

    async fn upstream_request_filter(
        &self,
        session: &mut Session,
        requete: &mut RequestHeader,
        ctx: &mut Self::CTX,
    ) -> Result<()> {
        for nom in EN_TETES_RETIRES {
            while requete.remove_header(nom).is_some() {}
        }
        if let Some(ip) = session.client_addr().and_then(|a| a.as_inet()) {
            requete.insert_header("x-forwarded-for", ip.ip().to_string())?;
        }
        requete.insert_header("x-forwarded-proto", "https")?;
        requete.insert_header("x-forwarded-host", ctx.hote.as_str())?;
        if requete.headers.get("host").is_none() {
            requete.insert_header("host", ctx.hote.as_str())?;
        }
        Ok(())
    }
}
