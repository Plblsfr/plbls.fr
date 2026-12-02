use std::{
    net::{IpAddr, SocketAddr},
    time::Duration,
};

use serde_json::json;

use super::execution::Suivi;
use crate::{
    moteur::{Etat, Sante},
    proxy::cibles::adresse,
    services::{HealthcheckService, Service, Sonde},
};

const SCRUTATION: Duration = Duration::from_millis(500);
const MARGE: Duration = Duration::from_secs(5);

pub async fn sonder(s: &Sonde, ip: IpAddr, delai: Duration) -> Result<String, String> {
    match s {
        Sonde::Commande => Err("sonde de commande : santé lue dans Docker".into()),
        Sonde::Tcp { port } => {
            let a = SocketAddr::new(ip, *port);
            match tokio::time::timeout(delai, tokio::net::TcpStream::connect(a)).await {
                Ok(Ok(_)) => Ok(format!("TCP {a} ouvert")),
                Ok(Err(e)) => Err(format!("TCP {a} : {e}")),
                Err(_) => Err(format!("TCP {a} : pas de réponse en {} s", delai.as_secs())),
            }
        }
        Sonde::Http { port, chemin } => {
            let url = format!("http://{}{chemin}", SocketAddr::new(ip, *port));
            match commun::http::client(delai).get(&url).send().await {
                Ok(r) if r.status().is_success() || r.status().is_redirection() => {
                    Ok(format!("GET {url} : {}", r.status().as_u16()))
                }
                Ok(r) => Err(format!("GET {url} : {}", r.status().as_u16())),
                Err(e) if e.is_timeout() => Err(format!(
                    "GET {url} : pas de réponse en {} s",
                    delai.as_secs()
                )),
                Err(e) => Err(format!("GET {url} : {}", commun_erreur(&e))),
            }
        }
    }
}

fn commun_erreur(e: &reqwest::Error) -> String {
    if e.is_connect() {
        "connexion refusée".into()
    } else {
        "requête en échec".into()
    }
}

pub fn plafond(h: &HealthcheckService) -> Duration {
    let s = |n: u32| Duration::from_secs(n.into());
    s(h.demarrage_s) + (s(h.intervalle_s) + s(h.delai_s)) * (h.essais + 1) + MARGE
}

async fn verifier_marche(
    suivi: &Suivi,
    id: &str,
) -> Result<crate::moteur::DetailConteneur, String> {
    let d = suivi
        .state
        .moteur()
        .inspecter(id)
        .await
        .map_err(|e| e.to_string())?;
    if !d.conteneur.etat.tourne() {
        return Err(match (d.conteneur.etat, d.code_sortie) {
            (Etat::Arrete, Some(c)) => format!("le conteneur s'est arrêté (code {c})"),
            (e, _) => format!("le conteneur ne tourne pas ({e:?})"),
        });
    }
    Ok(d)
}

pub async fn attendre(suivi: &Suivi, id: &str, s: &Service) -> Result<(), String> {
    let Some(h) = &s.definition.healthcheck else {
        verifier_marche(suivi, id).await?;
        suivi
            .noter(
                "health",
                json!({"attempt": 1, "ok": true, "message": "pas de healthcheck : conteneur démarré"}),
            )
            .await;
        return Ok(());
    };
    let sonde = h.sonde()?;
    let debut = tokio::time::Instant::now();
    let fin = debut + plafond(h);
    let intervalle = Duration::from_secs(h.intervalle_s.into());
    let delai = Duration::from_secs(h.delai_s.into());
    let demarrage = Duration::from_secs(h.demarrage_s.into());
    let mut echecs = 0;
    let mut essai = 0;
    loop {
        essai += 1;
        let d = verifier_marche(suivi, id).await?;
        let (ok, message) = match &sonde {
            Sonde::Commande => match d.conteneur.sante {
                Some(Sante::Saine) => (true, "healthcheck Docker : healthy".to_string()),
                None => (
                    true,
                    "aucun état de santé Docker : conteneur démarré".into(),
                ),
                Some(Sante::Malsaine) => {
                    suivi
                        .noter("health", json!({"attempt": essai, "ok": false, "message": "healthcheck Docker : unhealthy"}))
                        .await;
                    return Err("healthcheck Docker en échec (unhealthy)".into());
                }
                Some(Sante::Demarrage) => (false, "healthcheck Docker : starting".into()),
            },
            autre => {
                let Some(ip) = adresse(&d, &s.definition.reseaux) else {
                    return Err("le conteneur n'a pas d'adresse IP sur ses réseaux".into());
                };
                match sonder(autre, ip, delai).await {
                    Ok(m) => (true, m),
                    Err(m) => {
                        if debut.elapsed() >= demarrage {
                            echecs += 1;
                        }
                        (false, m)
                    }
                }
            }
        };
        suivi
            .noter(
                "health",
                json!({"attempt": essai, "ok": ok, "message": message}),
            )
            .await;
        if ok {
            return Ok(());
        }
        if echecs >= h.essais {
            return Err(format!("{echecs} essais de santé en échec : {message}"));
        }
        if tokio::time::Instant::now() >= fin {
            return Err(format!(
                "pas sain après {} s : {message}",
                debut.elapsed().as_secs()
            ));
        }
        let pause = match sonde {
            Sonde::Commande => SCRUTATION,
            _ => intervalle,
        };
        tokio::time::sleep(pause.min(fin.saturating_duration_since(tokio::time::Instant::now())))
            .await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn sondes_http_et_tcp() {
        let ecoute = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = ecoute.local_addr().unwrap().port();
        let app = axum::Router::new()
            .route("/sante", axum::routing::get(|| async { "ok" }))
            .route(
                "/malade",
                axum::routing::get(|| async { axum::http::StatusCode::SERVICE_UNAVAILABLE }),
            );
        let t = tokio::spawn(async move { axum::serve(ecoute, app).await.ok() });
        let ip: IpAddr = "127.0.0.1".parse().unwrap();
        let d = Duration::from_secs(2);
        let http = |chemin: &str| Sonde::Http {
            port,
            chemin: chemin.into(),
        };
        assert!(
            sonder(&http("/sante"), ip, d)
                .await
                .unwrap()
                .ends_with(": 200")
        );
        assert!(
            sonder(&http("/malade"), ip, d)
                .await
                .unwrap_err()
                .ends_with(": 503")
        );
        assert!(sonder(&Sonde::Tcp { port }, ip, d).await.is_ok());
        t.abort();
        let _ = t.await;
        let libre = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let ferme = libre.local_addr().unwrap().port();
        drop(libre);
        assert!(sonder(&Sonde::Tcp { port: ferme }, ip, d).await.is_err());
        assert!(
            sonder(
                &Sonde::Http {
                    port: ferme,
                    chemin: "/".into()
                },
                ip,
                d
            )
            .await
            .unwrap_err()
            .contains("connexion refusée")
        );
    }
}
