use aws_lc_rs::hmac;
use sha2::{Digest, Sha256};

use crate::config::S3;

const VIDE: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

#[derive(Debug)]
pub enum Erreur {
    Introuvable,
    Autre(String),
}

impl std::fmt::Display for Erreur {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Erreur::Introuvable => f.write_str("objet introuvable"),
            Erreur::Autre(e) => f.write_str(e),
        }
    }
}

fn hex(o: &[u8]) -> String {
    o.iter().map(|b| format!("{b:02x}")).collect()
}

fn mac(cle: &[u8], donnee: &str) -> Vec<u8> {
    hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, cle), donnee.as_bytes())
        .as_ref()
        .to_vec()
}

pub struct Signature<'a> {
    pub acces: &'a str,
    pub secret: &'a str,
    pub region: &'a str,
    pub horodatage: &'a str,
}

impl Signature<'_> {
    pub fn autorisation(
        &self,
        methode: &str,
        chemin: &str,
        entetes: &[(&str, &str)],
        empreinte: &str,
    ) -> String {
        let mut e: Vec<(String, &str)> = entetes
            .iter()
            .map(|(k, v)| (k.to_ascii_lowercase(), v.trim()))
            .collect();
        e.sort();
        let signes = e
            .iter()
            .map(|(k, _)| k.as_str())
            .collect::<Vec<_>>()
            .join(";");
        let canoniques: String = e.iter().map(|(k, v)| format!("{k}:{v}\n")).collect();
        let requete = format!("{methode}\n{chemin}\n\n{canoniques}\n{signes}\n{empreinte}");
        let jour = &self.horodatage[..8];
        let portee = format!("{jour}/{}/s3/aws4_request", self.region);
        let a_signer = format!(
            "AWS4-HMAC-SHA256\n{}\n{portee}\n{}",
            self.horodatage,
            hex(&Sha256::digest(requete.as_bytes()))
        );
        let k = mac(format!("AWS4{}", self.secret).as_bytes(), jour);
        let k = mac(&k, self.region);
        let k = mac(&k, "s3");
        let k = mac(&k, "aws4_request");
        format!(
            "AWS4-HMAC-SHA256 Credential={}/{portee}, SignedHeaders={signes}, Signature={}",
            self.acces,
            hex(&mac(&k, &a_signer))
        )
    }
}

pub struct Stockage {
    cfg: S3,
    hote: String,
    http: reqwest::Client,
}

impl Stockage {
    pub fn new(cfg: &S3, http: reqwest::Client) -> Self {
        let hote = cfg
            .endpoint
            .split_once("://")
            .map_or(cfg.endpoint.as_str(), |(_, h)| h)
            .split('/')
            .next()
            .unwrap_or_default()
            .to_string();
        Self {
            cfg: cfg.clone(),
            hote,
            http,
        }
    }

    fn requete(
        &self,
        methode: reqwest::Method,
        cle: &str,
        plage: Option<&str>,
        empreinte: &str,
    ) -> reqwest::RequestBuilder {
        let chemin = format!("/{}/{cle}", self.cfg.bucket);
        let horodatage = chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
        let mut entetes = vec![
            ("host", self.hote.as_str()),
            ("x-amz-content-sha256", empreinte),
            ("x-amz-date", horodatage.as_str()),
        ];
        if let Some(p) = plage {
            entetes.push(("range", p));
        }
        let autorisation = Signature {
            acces: &self.cfg.access_key,
            secret: &self.cfg.secret_key,
            region: &self.cfg.region,
            horodatage: &horodatage,
        }
        .autorisation(methode.as_str(), &chemin, &entetes, empreinte);
        let mut r = self
            .http
            .request(methode, format!("{}{chemin}", self.cfg.endpoint))
            .header("authorization", autorisation);
        for (k, v) in entetes.into_iter().filter(|(k, _)| *k != "host") {
            r = r.header(k, v);
        }
        r
    }

    pub async fn deposer(
        &self,
        cle: &str,
        corps: reqwest::Body,
        longueur: u64,
    ) -> Result<(), Erreur> {
        let r = self
            .requete(reqwest::Method::PUT, cle, None, "UNSIGNED-PAYLOAD")
            .header("content-length", longueur)
            .header("content-type", "application/octet-stream")
            .body(corps)
            .send()
            .await
            .map_err(|e| Erreur::Autre(format!("S3 PUT {cle} : {e}")))?;
        if !r.status().is_success() {
            return Err(Erreur::Autre(format!(
                "S3 PUT {cle} : HTTP {}",
                r.status().as_u16()
            )));
        }
        Ok(())
    }

    pub async fn lire(&self, cle: &str, debut: u64, fin: u64) -> Result<Vec<u8>, Erreur> {
        let plage = format!("bytes={debut}-{fin}");
        let r = self
            .requete(reqwest::Method::GET, cle, Some(&plage), VIDE)
            .send()
            .await
            .map_err(|e| Erreur::Autre(format!("S3 GET {cle} : {e}")))?;
        match r.status().as_u16() {
            200 | 206 => {}
            404 => return Err(Erreur::Introuvable),
            s => return Err(Erreur::Autre(format!("S3 GET {cle} : HTTP {s}"))),
        }
        let complet = r.status().as_u16() == 200;
        let octets = r
            .bytes()
            .await
            .map_err(|e| Erreur::Autre(format!("S3 GET {cle} : {e}")))?;
        let octets = if complet {
            octets
                .get(debut as usize..=(fin as usize).min(octets.len().saturating_sub(1)))
                .unwrap_or_default()
                .to_vec()
        } else {
            octets.to_vec()
        };
        if octets.len() as u64 != fin - debut + 1 {
            return Err(Erreur::Autre(format!("S3 GET {cle} : objet tronqué")));
        }
        Ok(octets)
    }

    pub async fn supprimer(&self, cle: &str) -> Result<(), Erreur> {
        let r = self
            .requete(reqwest::Method::DELETE, cle, None, VIDE)
            .send()
            .await
            .map_err(|e| Erreur::Autre(format!("S3 DELETE {cle} : {e}")))?;
        match r.status().as_u16() {
            200 | 204 | 404 => Ok(()),
            s => Err(Erreur::Autre(format!("S3 DELETE {cle} : HTTP {s}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_de_l_exemple_aws() {
        let s = Signature {
            acces: "AKIAIOSFODNN7EXAMPLE",
            secret: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
            region: "us-east-1",
            horodatage: "20130524T000000Z",
        };
        let a = s.autorisation(
            "GET",
            "/test.txt",
            &[
                ("Host", "examplebucket.s3.amazonaws.com"),
                ("x-amz-date", "20130524T000000Z"),
                ("Range", "bytes=0-9"),
                ("x-amz-content-sha256", VIDE),
            ],
            VIDE,
        );
        assert_eq!(
            a,
            "AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request, \
             SignedHeaders=host;range;x-amz-content-sha256;x-amz-date, \
             Signature=f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"
        );
    }

    #[tokio::test]
    async fn aller_retour_sur_un_vrai_s3() {
        let Ok(endpoint) = std::env::var("TEST_S3_URL") else {
            eprintln!("ignoré : TEST_S3_URL absent");
            return;
        };
        let lire = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.to_string());
        let s = Stockage::new(
            &S3 {
                endpoint,
                region: lire("TEST_S3_REGION", "us-east-1"),
                bucket: lire("TEST_S3_BUCKET", "pellicule"),
                access_key: lire("TEST_S3_ACCESS_KEY", "test"),
                secret_key: lire("TEST_S3_SECRET_KEY", "test"),
            },
            reqwest::Client::new(),
        );
        let cle = format!("tests/{}", uuid::Uuid::new_v4());
        let contenu: Vec<u8> = (0..3_000_000u32).map(|i| (i % 251) as u8).collect();
        let morceaux: Vec<Result<axum::body::Bytes, std::io::Error>> = contenu
            .chunks(65536)
            .map(|c| Ok(axum::body::Bytes::copy_from_slice(c)))
            .collect();
        s.deposer(
            &cle,
            reqwest::Body::wrap_stream(futures_util::stream::iter(morceaux)),
            contenu.len() as u64,
        )
        .await
        .unwrap();
        assert_eq!(s.lire(&cle, 10, 19).await.unwrap(), &contenu[10..20]);
        assert_eq!(
            s.lire(&cle, 2_999_990, 2_999_999).await.unwrap(),
            &contenu[2_999_990..]
        );
        s.supprimer(&cle).await.unwrap();
        assert!(matches!(s.lire(&cle, 0, 1).await, Err(Erreur::Introuvable)));
        s.supprimer(&cle).await.unwrap();
    }

    #[test]
    fn hote_sans_schema_ni_chemin() {
        let s = |e: &str| {
            Stockage::new(
                &S3 {
                    endpoint: e.into(),
                    region: "gra".into(),
                    bucket: "b".into(),
                    access_key: "a".into(),
                    secret_key: "s".into(),
                },
                reqwest::Client::new(),
            )
            .hote
        };
        assert_eq!(
            s("https://s3.gra.io.cloud.ovh.net"),
            "s3.gra.io.cloud.ovh.net"
        );
        assert_eq!(s("http://127.0.0.1:9000"), "127.0.0.1:9000");
    }
}
