use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    sync::Mutex,
    time::{Duration, Instant},
};

use serde::Serialize;
use serde_json::{Value, json};

use crate::config::Config;

pub const TRACE_V4: &str = "https://1.1.1.1/cdn-cgi/trace";
pub const TRACE_V6: &str = "https://[2606:4700:4700::1111]/cdn-cgi/trace";
pub const GARDE: Duration = Duration::from_secs(600);
const DELAI: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Config,
    Detected,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IpPublique {
    pub v4: Option<Ipv4Addr>,
    pub v6: Option<Ipv6Addr>,
    pub source: Source,
}

impl IpPublique {
    pub fn vue(&self) -> Value {
        json!({
            "v4": self.v4.map(|ip| ip.to_string()),
            "v6": self.v6.map(|ip| ip.to_string()),
            "source": self.source,
        })
    }
}

pub fn lire_trace(texte: &str) -> Option<IpAddr> {
    texte
        .lines()
        .find_map(|l| l.trim().strip_prefix("ip="))
        .and_then(|ip| ip.trim().parse().ok())
}

async fn detecter_une(http: &reqwest::Client, url: &str) -> Option<IpAddr> {
    let r = match http.get(url).send().await {
        Ok(r) if r.status().is_success() => r,
        Ok(r) => {
            tracing::warn!("IP publique : {url} répond {}", r.status().as_u16());
            return None;
        }
        Err(e) => {
            tracing::info!(
                "IP publique : {url} injoignable ({})",
                commun::http::cause(&e)
            );
            return None;
        }
    };
    lire_trace(&r.text().await.ok()?)
}

#[derive(Default)]
pub struct Detection {
    cache: Mutex<Option<(Instant, IpPublique)>>,
}

impl Detection {
    pub async fn obtenir(&self, cfg: &Config) -> IpPublique {
        if cfg.ipv4.is_some() || cfg.ipv6.is_some() {
            return IpPublique {
                v4: cfg.ipv4,
                v6: cfg.ipv6,
                source: Source::Config,
            };
        }
        if let Some((t, ip)) = *self.cache.lock().unwrap()
            && t.elapsed() < GARDE
        {
            return ip;
        }
        let http = commun::http::client(DELAI);
        let (a, b) = tokio::join!(
            detecter_une(&http, &cfg.trace_v4),
            detecter_une(&http, &cfg.trace_v6)
        );
        let v4 = match a {
            Some(IpAddr::V4(ip)) => Some(ip),
            _ => None,
        };
        let v6 = match b {
            Some(IpAddr::V6(ip)) => Some(ip),
            _ => None,
        };
        if v4.is_none() && v6.is_none() {
            return IpPublique {
                v4,
                v6,
                source: Source::None,
            };
        }
        let ip = IpPublique {
            v4,
            v6,
            source: Source::Detected,
        };
        *self.cache.lock().unwrap() = Some((Instant::now(), ip));
        ip
    }
}
