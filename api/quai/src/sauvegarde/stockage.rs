use std::{
    collections::{BTreeMap, HashMap},
    future::Future,
    pin::Pin,
    sync::Mutex,
    time::Duration,
};

use chrono::{DateTime, Utc};
use hmac::{Hmac, KeyInit, Mac};
use reqwest::{Method, StatusCode, Url};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use super::hex;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Objet {
    pub cle: String,
    pub taille: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErreurStockage {
    Introuvable(String),
    Refuse(String),
    Indisponible(String),
    Invalide(String),
}

impl std::fmt::Display for ErreurStockage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErreurStockage::Introuvable(m) => write!(f, "stockage introuvable : {m}"),
            ErreurStockage::Refuse(m) => write!(f, "accès au stockage refusé : {m}"),
            ErreurStockage::Indisponible(m) => write!(f, "stockage indisponible : {m}"),
            ErreurStockage::Invalide(m) => write!(f, "stockage : requête invalide : {m}"),
        }
    }
}

impl std::error::Error for ErreurStockage {}

pub type Fut<'a, T> = Pin<Box<dyn Future<Output = Result<T, ErreurStockage>> + Send + 'a>>;

pub trait Stockage: Send + Sync {
    fn mettre<'a>(&'a self, cle: &'a str, octets: Vec<u8>) -> Fut<'a, ()>;
    fn lire<'a>(&'a self, cle: &'a str) -> Fut<'a, Option<Vec<u8>>>;
    fn supprimer<'a>(&'a self, cle: &'a str) -> Fut<'a, ()>;
    fn lister<'a>(&'a self, prefixe: &'a str) -> Fut<'a, Vec<Objet>>;
}

#[derive(Default)]
pub struct StockageMemoire {
    objets: Mutex<BTreeMap<String, Vec<u8>>>,
}

impl StockageMemoire {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn objets(&self) -> BTreeMap<String, Vec<u8>> {
        self.objets.lock().expect("verrou").clone()
    }

    pub fn remplacer(&self, cle: &str, octets: Vec<u8>) {
        self.objets
            .lock()
            .expect("verrou")
            .insert(cle.to_string(), octets);
    }
}

impl Stockage for StockageMemoire {
    fn mettre<'a>(&'a self, cle: &'a str, octets: Vec<u8>) -> Fut<'a, ()> {
        Box::pin(async move {
            self.remplacer(cle, octets);
            Ok(())
        })
    }

    fn lire<'a>(&'a self, cle: &'a str) -> Fut<'a, Option<Vec<u8>>> {
        Box::pin(async move { Ok(self.objets.lock().expect("verrou").get(cle).cloned()) })
    }

    fn supprimer<'a>(&'a self, cle: &'a str) -> Fut<'a, ()> {
        Box::pin(async move {
            self.objets.lock().expect("verrou").remove(cle);
            Ok(())
        })
    }

    fn lister<'a>(&'a self, prefixe: &'a str) -> Fut<'a, Vec<Objet>> {
        Box::pin(async move {
            Ok(self
                .objets
                .lock()
                .expect("verrou")
                .range(prefixe.to_string()..)
                .take_while(|(k, _)| k.starts_with(prefixe))
                .map(|(k, v)| Objet {
                    cle: k.clone(),
                    taille: v.len() as u64,
                })
                .collect())
        })
    }
}

pub struct ConfigS3 {
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    pub access_key_id: String,
    pub secret_access_key: Zeroizing<String>,
}

impl std::fmt::Debug for ConfigS3 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConfigS3")
            .field("endpoint", &self.endpoint)
            .field("region", &self.region)
            .field("bucket", &self.bucket)
            .field("access_key_id", &self.access_key_id)
            .field("secret_access_key", &"…")
            .finish()
    }
}

pub struct StockageS3 {
    base: Url,
    hote: String,
    region: String,
    bucket: String,
    access_key_id: String,
    secret: Zeroizing<String>,
    http: reqwest::Client,
    essais: u32,
}

impl std::fmt::Debug for StockageS3 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StockageS3")
            .field("base", &self.base.as_str())
            .field("region", &self.region)
            .field("bucket", &self.bucket)
            .finish_non_exhaustive()
    }
}

const SERVICE: &str = "s3";
const CORPS_VIDE: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

fn invalide(m: &str) -> ErreurStockage {
    ErreurStockage::Invalide(m.to_string())
}

pub fn bucket_valide(b: &str) -> bool {
    (3..=63).contains(&b.len())
        && b.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'.' || c == b'-')
        && b.as_bytes()[0].is_ascii_alphanumeric()
        && b.as_bytes()[b.len() - 1].is_ascii_alphanumeric()
        && !b.contains("..")
}

impl StockageS3 {
    pub fn new(config: ConfigS3) -> Result<Self, ErreurStockage> {
        Self::construire(config, false)
    }

    #[cfg(test)]
    pub(crate) fn sans_tls(config: ConfigS3) -> Result<Self, ErreurStockage> {
        Self::construire(config, true)
    }

    fn construire(c: ConfigS3, http_permis: bool) -> Result<Self, ErreurStockage> {
        let base =
            Url::parse(c.endpoint.trim()).map_err(|_| invalide("endpoint : URL invalide"))?;
        if base.scheme() != "https" && !(http_permis && base.scheme() == "http") {
            return Err(invalide("endpoint : https:// attendu"));
        }
        if base.host_str().is_none_or(str::is_empty)
            || !matches!(base.path(), "" | "/")
            || base.query().is_some()
            || base.fragment().is_some()
            || !base.username().is_empty()
            || base.password().is_some()
        {
            return Err(invalide("endpoint : seulement https://hôte[:port] attendu"));
        }
        let hote = match base.port() {
            Some(p) => format!("{}:{p}", base.host_str().unwrap_or_default()),
            None => base.host_str().unwrap_or_default().to_string(),
        };
        if c.region.is_empty()
            || c.region.len() > 64
            || !c
                .region
                .bytes()
                .all(|o| o.is_ascii_alphanumeric() || o == b'-' || o == b'_')
        {
            return Err(invalide("region invalide"));
        }
        if !bucket_valide(&c.bucket) {
            return Err(invalide("bucket invalide"));
        }
        if c.access_key_id.is_empty()
            || c.access_key_id.len() > 256
            || !c.access_key_id.bytes().all(|o| o.is_ascii_graphic())
        {
            return Err(invalide("access_key_id invalide"));
        }
        if c.secret_access_key.is_empty() || c.secret_access_key.chars().any(char::is_control) {
            return Err(invalide("secret_access_key invalide"));
        }
        Ok(Self {
            base,
            hote,
            region: c.region,
            bucket: c.bucket,
            access_key_id: c.access_key_id,
            secret: c.secret_access_key,
            http: commun::http::client(Duration::from_secs(300)),
            essais: 3,
        })
    }

    fn chemin(&self, cle: Option<&str>) -> String {
        match cle {
            Some(k) => format!("/{}/{}", self.bucket, encoder(k, false)),
            None => format!("/{}", self.bucket),
        }
    }

    async fn envoyer(
        &self,
        methode: Method,
        cle: Option<&str>,
        requete: &[(String, String)],
        corps: &[u8],
    ) -> Result<(StatusCode, Vec<u8>), ErreurStockage> {
        let mut attente = Duration::from_millis(500);
        let mut essai = 1;
        loop {
            match self.une_fois(methode.clone(), cle, requete, corps).await {
                Err(ErreurStockage::Indisponible(_)) if essai < self.essais => {
                    tokio::time::sleep(attente).await;
                    attente *= 2;
                    essai += 1;
                }
                r => return r,
            }
        }
    }

    async fn une_fois(
        &self,
        methode: Method,
        cle: Option<&str>,
        requete: &[(String, String)],
        corps: &[u8],
    ) -> Result<(StatusCode, Vec<u8>), ErreurStockage> {
        let chemin = self.chemin(cle);
        let mut url = format!("{}{}", self.base.as_str().trim_end_matches('/'), chemin);
        let qs = requete_canonique(requete);
        if !qs.is_empty() {
            url.push('?');
            url.push_str(&qs);
        }
        let empreinte = if corps.is_empty() {
            CORPS_VIDE.to_string()
        } else {
            hex(&Sha256::digest(corps))
        };
        let quand = Utc::now();
        let date = quand.format("%Y%m%dT%H%M%SZ").to_string();
        let entetes = BTreeMap::from([
            ("host".to_string(), self.hote.clone()),
            ("x-amz-content-sha256".to_string(), empreinte.clone()),
            ("x-amz-date".to_string(), date.clone()),
        ]);
        let auth = autorisation(
            &Identifiants {
                access_key_id: &self.access_key_id,
                secret: &self.secret,
                region: &self.region,
            },
            quand,
            &RequeteSignee {
                methode: methode.as_str(),
                chemin: &chemin,
                requete,
                entetes: &entetes,
                empreinte_corps: &empreinte,
            },
        );
        let mut r = self
            .http
            .request(methode, &url)
            .header("x-amz-content-sha256", empreinte)
            .header("x-amz-date", date)
            .header("authorization", auth);
        if !corps.is_empty() {
            r = r.body(corps.to_vec());
        }
        let rep = r
            .send()
            .await
            .map_err(|e| ErreurStockage::Indisponible(commun::http::cause(&e)))?;
        let statut = rep.status();
        let octets = rep
            .bytes()
            .await
            .map_err(|e| ErreurStockage::Indisponible(commun::http::cause(&e)))?
            .to_vec();
        Ok((statut, octets))
    }

    async fn lister_page(
        &self,
        prefixe: &str,
        jeton: Option<&str>,
    ) -> Result<PageListe, ErreurStockage> {
        let mut requete = vec![
            ("list-type".to_string(), "2".to_string()),
            ("prefix".to_string(), prefixe.to_string()),
        ];
        if let Some(j) = jeton {
            requete.push(("continuation-token".to_string(), j.to_string()));
        }
        let (statut, corps) = self.envoyer(Method::GET, None, &requete, &[]).await?;
        if !statut.is_success() {
            return Err(erreur(statut, &corps));
        }
        let texte = std::str::from_utf8(&corps).map_err(|_| invalide("liste illisible"))?;
        quick_xml::de::from_str::<PageListe>(texte).map_err(|_| invalide("liste illisible"))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PageListe {
    #[serde(default)]
    contents: Vec<ContenuListe>,
    #[serde(default)]
    is_truncated: bool,
    next_continuation_token: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ContenuListe {
    key: String,
    size: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ErreurXml {
    code: Option<String>,
}

fn code_erreur(corps: &[u8]) -> Option<String> {
    let texte = std::str::from_utf8(corps).ok()?;
    let code = quick_xml::de::from_str::<ErreurXml>(texte).ok()?.code?;
    code.chars()
        .all(|c| c.is_ascii_alphanumeric())
        .then_some(code)
}

fn erreur(statut: StatusCode, corps: &[u8]) -> ErreurStockage {
    let code = code_erreur(corps).unwrap_or_else(|| format!("HTTP {}", statut.as_u16()));
    match statut.as_u16() {
        401 | 403 => ErreurStockage::Refuse(code),
        404 => ErreurStockage::Introuvable(code),
        408 | 429 | 500.. => ErreurStockage::Indisponible(code),
        _ => ErreurStockage::Invalide(code),
    }
}

impl Stockage for StockageS3 {
    fn mettre<'a>(&'a self, cle: &'a str, octets: Vec<u8>) -> Fut<'a, ()> {
        Box::pin(async move {
            let (statut, corps) = self.envoyer(Method::PUT, Some(cle), &[], &octets).await?;
            if statut.is_success() {
                Ok(())
            } else {
                Err(erreur(statut, &corps))
            }
        })
    }

    fn lire<'a>(&'a self, cle: &'a str) -> Fut<'a, Option<Vec<u8>>> {
        Box::pin(async move {
            let (statut, corps) = self.envoyer(Method::GET, Some(cle), &[], &[]).await?;
            if statut.is_success() {
                return Ok(Some(corps));
            }
            if statut == StatusCode::NOT_FOUND {
                let code = code_erreur(&corps);
                if code.as_deref().is_none_or(|c| c == "NoSuchKey") {
                    return Ok(None);
                }
            }
            Err(erreur(statut, &corps))
        })
    }

    fn supprimer<'a>(&'a self, cle: &'a str) -> Fut<'a, ()> {
        Box::pin(async move {
            let (statut, corps) = self.envoyer(Method::DELETE, Some(cle), &[], &[]).await?;
            if statut.is_success()
                || (statut == StatusCode::NOT_FOUND
                    && code_erreur(&corps)
                        .as_deref()
                        .is_none_or(|c| c == "NoSuchKey"))
            {
                Ok(())
            } else {
                Err(erreur(statut, &corps))
            }
        })
    }

    fn lister<'a>(&'a self, prefixe: &'a str) -> Fut<'a, Vec<Objet>> {
        Box::pin(async move {
            let mut objets = Vec::new();
            let mut jeton: Option<String> = None;
            loop {
                let page = self.lister_page(prefixe, jeton.as_deref()).await?;
                objets.extend(page.contents.into_iter().map(|c| Objet {
                    cle: c.key,
                    taille: c.size,
                }));
                match (page.is_truncated, page.next_continuation_token) {
                    (true, Some(j)) if Some(&j) != jeton.as_ref() => jeton = Some(j),
                    (true, _) => return Err(invalide("pagination sans jeton de suite")),
                    (false, _) => return Ok(objets),
                }
            }
        })
    }
}

pub fn encoder(texte: &str, barre: bool) -> String {
    let mut s = String::with_capacity(texte.len());
    for o in texte.bytes() {
        if o.is_ascii_alphanumeric()
            || matches!(o, b'-' | b'_' | b'.' | b'~')
            || (o == b'/' && !barre)
        {
            s.push(o as char);
        } else {
            s.push_str(&format!("%{o:02X}"));
        }
    }
    s
}

pub(crate) fn requete_canonique(requete: &[(String, String)]) -> String {
    let mut paires: Vec<(String, String)> = requete
        .iter()
        .map(|(k, v)| (encoder(k, true), encoder(v, true)))
        .collect();
    paires.sort();
    paires
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("&")
}

pub(crate) struct Identifiants<'a> {
    pub access_key_id: &'a str,
    pub secret: &'a str,
    pub region: &'a str,
}

pub(crate) struct RequeteSignee<'a> {
    pub methode: &'a str,
    pub chemin: &'a str,
    pub requete: &'a [(String, String)],
    pub entetes: &'a BTreeMap<String, String>,
    pub empreinte_corps: &'a str,
}

fn hmac(cle: &[u8], donnees: &[u8]) -> Zeroizing<Vec<u8>> {
    let mut m = Hmac::<Sha256>::new_from_slice(cle).expect("clé HMAC");
    m.update(donnees);
    Zeroizing::new(m.finalize().into_bytes().to_vec())
}

pub(crate) fn autorisation(
    id: &Identifiants<'_>,
    quand: DateTime<Utc>,
    r: &RequeteSignee<'_>,
) -> String {
    let date_heure = quand.format("%Y%m%dT%H%M%SZ").to_string();
    let jour = quand.format("%Y%m%d").to_string();
    let portee = format!("{jour}/{}/{SERVICE}/aws4_request", id.region);
    let entetes: HashMap<String, String> = r
        .entetes
        .iter()
        .map(|(k, v)| {
            (
                k.to_ascii_lowercase(),
                v.split_whitespace().collect::<Vec<_>>().join(" "),
            )
        })
        .collect();
    let mut noms: Vec<&String> = entetes.keys().collect();
    noms.sort();
    let canoniques: String = noms
        .iter()
        .map(|k| format!("{k}:{}\n", entetes[*k]))
        .collect();
    let signees = noms
        .iter()
        .map(|k| k.as_str())
        .collect::<Vec<_>>()
        .join(";");
    let canonique = format!(
        "{}\n{}\n{}\n{canoniques}\n{signees}\n{}",
        r.methode,
        r.chemin,
        requete_canonique(r.requete),
        r.empreinte_corps
    );
    let a_signer = format!(
        "AWS4-HMAC-SHA256\n{date_heure}\n{portee}\n{}",
        hex(&Sha256::digest(canonique.as_bytes()))
    );
    let k_secret = Zeroizing::new(format!("AWS4{}", id.secret));
    let k_date = hmac(k_secret.as_bytes(), jour.as_bytes());
    let k_region = hmac(&k_date, id.region.as_bytes());
    let k_service = hmac(&k_region, SERVICE.as_bytes());
    let k_signature = hmac(&k_service, b"aws4_request");
    let signature = hex(&hmac(&k_signature, a_signer.as_bytes()));
    format!(
        "AWS4-HMAC-SHA256 Credential={}/{portee}, SignedHeaders={signees}, Signature={signature}",
        id.access_key_id
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use axum::{
        Router,
        body::Bytes,
        extract::{Query, State},
        http::{HeaderMap, Method as Methode, Uri},
        response::{IntoResponse, Response},
    };
    use chrono::TimeZone;
    use std::sync::Arc;

    const ACCES: &str = "AKIAIOSFODNN7EXAMPLE";
    const SECRET: &str = "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY";

    fn signer_exemple(chemin: &str, requete: &[(&str, &str)], entetes: &[(&str, &str)]) -> String {
        let requete: Vec<(String, String)> = requete
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let entetes: BTreeMap<String, String> = entetes
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        autorisation(
            &Identifiants {
                access_key_id: ACCES,
                secret: SECRET,
                region: "us-east-1",
            },
            Utc.with_ymd_and_hms(2013, 5, 24, 0, 0, 0).unwrap(),
            &RequeteSignee {
                methode: "GET",
                chemin,
                requete: &requete,
                entetes: &entetes,
                empreinte_corps: CORPS_VIDE,
            },
        )
    }

    #[test]
    fn vecteur_aws_get_objet() {
        let a = signer_exemple(
            "/test.txt",
            &[],
            &[
                ("Host", "examplebucket.s3.amazonaws.com"),
                ("Range", "bytes=0-9"),
                ("x-amz-content-sha256", CORPS_VIDE),
                ("x-amz-date", "20130524T000000Z"),
            ],
        );
        assert_eq!(
            a,
            "AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request, \
             SignedHeaders=host;range;x-amz-content-sha256;x-amz-date, \
             Signature=f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"
        );
    }

    #[test]
    fn vecteur_aws_liste() {
        let a = signer_exemple(
            "/",
            &[("max-keys", "2"), ("prefix", "J")],
            &[
                ("host", "examplebucket.s3.amazonaws.com"),
                ("x-amz-content-sha256", CORPS_VIDE),
                ("x-amz-date", "20130524T000000Z"),
            ],
        );
        assert!(
            a.ends_with(
                "Signature=34b48302e7b5fa45bde8084f4b7868a86f0a534bc59db6670ed5711ef69dc6f7"
            ),
            "{a}"
        );
    }

    #[test]
    fn encodage() {
        assert_eq!(encoder("a b/c+d=é~", false), "a%20b/c%2Bd%3D%C3%A9~");
        assert_eq!(encoder("a/b", true), "a%2Fb");
        let q = vec![
            ("prefix".to_string(), "x/".to_string()),
            ("list-type".to_string(), "2".to_string()),
        ];
        assert_eq!(requete_canonique(&q), "list-type=2&prefix=x%2F");
    }

    #[test]
    fn configuration_validee_sans_fuite() {
        let c = |endpoint: &str, bucket: &str| ConfigS3 {
            endpoint: endpoint.into(),
            region: "gra".into(),
            bucket: bucket.into(),
            access_key_id: "ak".into(),
            secret_access_key: Zeroizing::new("tres-secret".into()),
        };
        assert!(StockageS3::new(c("https://s3.gra.io.cloud.ovh.net", "sauvegardes")).is_ok());
        assert!(StockageS3::new(c("https://s3.gra.io.cloud.ovh.net/", "sauvegardes")).is_ok());
        for (e, b) in [
            ("http://s3.example", "sauvegardes"),
            ("https://s3.example/chemin", "sauvegardes"),
            ("https://u:p@s3.example", "sauvegardes"),
            ("pas une url", "sauvegardes"),
            ("https://s3.example", "Majuscules"),
            ("https://s3.example", "ab"),
            ("https://s3.example", "a/b"),
        ] {
            assert!(
                matches!(StockageS3::new(c(e, b)), Err(ErreurStockage::Invalide(_))),
                "{e} {b}"
            );
        }
        assert!(!format!("{:?}", c("https://x", "b")).contains("tres-secret"));
        let s = StockageS3::new(c("https://s3.example", "sauvegardes")).unwrap();
        assert!(!format!("{s:?}").contains("tres-secret"));
    }

    #[derive(Default)]
    pub struct FauxS3 {
        pub objets: Mutex<BTreeMap<String, Vec<u8>>>,
        pub pages: Mutex<u32>,
    }

    pub const PAR_PAGE: usize = 2;

    fn xml(statut: u16, code: &str) -> Response {
        (
            axum::http::StatusCode::from_u16(statut).unwrap(),
            format!(
                "<?xml version=\"1.0\"?><Error><Code>{code}</Code><Message>m</Message></Error>"
            ),
        )
            .into_response()
    }

    fn echapper(s: &str) -> String {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }

    async fn traiter(
        State(etat): State<Arc<FauxS3>>,
        methode: Methode,
        uri: Uri,
        Query(requete): Query<Vec<(String, String)>>,
        entetes: HeaderMap,
        corps: Bytes,
    ) -> Response {
        let texte = |n: &str| {
            entetes
                .get(n)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_string()
        };
        let empreinte = hex(&Sha256::digest(&corps));
        if texte("x-amz-content-sha256") != empreinte {
            return xml(400, "XAmzContentSHA256Mismatch");
        }
        let quand = chrono::NaiveDateTime::parse_from_str(&texte("x-amz-date"), "%Y%m%dT%H%M%SZ")
            .map(|d| d.and_utc());
        let Ok(quand) = quand else {
            return xml(403, "AccessDenied");
        };
        let signes = BTreeMap::from([
            ("host".to_string(), texte("host")),
            ("x-amz-content-sha256".to_string(), empreinte.clone()),
            ("x-amz-date".to_string(), texte("x-amz-date")),
        ]);
        let attendu = autorisation(
            &Identifiants {
                access_key_id: ACCES,
                secret: SECRET,
                region: "gra",
            },
            quand,
            &RequeteSignee {
                methode: methode.as_str(),
                chemin: uri.path(),
                requete: &requete,
                entetes: &signes,
                empreinte_corps: &empreinte,
            },
        );
        if texte("authorization") != attendu {
            return xml(403, "SignatureDoesNotMatch");
        }
        let chemin = uri.path().trim_start_matches('/');
        let (bucket, cle) = chemin.split_once('/').unwrap_or((chemin, ""));
        if bucket != "seau" {
            return xml(404, "NoSuchBucket");
        }
        let cle = percent_decode(cle);
        let mut objets = etat.objets.lock().unwrap();
        match (methode, cle.is_empty()) {
            (Methode::PUT, false) => {
                objets.insert(cle, corps.to_vec());
                axum::http::StatusCode::OK.into_response()
            }
            (Methode::GET, false) => match objets.get(&cle) {
                Some(o) => o.clone().into_response(),
                None => xml(404, "NoSuchKey"),
            },
            (Methode::DELETE, false) => {
                objets.remove(&cle);
                axum::http::StatusCode::NO_CONTENT.into_response()
            }
            (Methode::GET, true) => {
                *etat.pages.lock().unwrap() += 1;
                let q: HashMap<String, String> = requete.into_iter().collect();
                let prefixe = q.get("prefix").cloned().unwrap_or_default();
                let apres = q
                    .get("continuation-token")
                    .map(|j| j.strip_prefix("jeton/+=&").unwrap_or("").to_string());
                let tout: Vec<(&String, &Vec<u8>)> = objets
                    .iter()
                    .filter(|(k, _)| {
                        k.starts_with(&prefixe) && apres.as_ref().is_none_or(|a| *k > a)
                    })
                    .collect();
                let page = &tout[..tout.len().min(PAR_PAGE)];
                let suite = tout.len() > PAR_PAGE;
                let mut x = String::from(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?><ListBucketResult><Name>seau</Name>",
                );
                for (k, v) in page {
                    x.push_str(&format!(
                        "<Contents><Key>{}</Key><LastModified>2026-01-01T00:00:00.000Z</LastModified><Size>{}</Size><StorageClass>STANDARD</StorageClass></Contents>",
                        echapper(k),
                        v.len()
                    ));
                }
                x.push_str(&format!("<IsTruncated>{suite}</IsTruncated>"));
                if suite {
                    x.push_str(&format!(
                        "<NextContinuationToken>{}</NextContinuationToken>",
                        echapper(&format!("jeton/+=&{}", page.last().unwrap().0))
                    ));
                }
                x.push_str("</ListBucketResult>");
                x.into_response()
            }
            _ => xml(400, "InvalidRequest"),
        }
    }

    fn percent_decode(s: &str) -> String {
        let o = s.as_bytes();
        let mut sortie = Vec::new();
        let mut i = 0;
        while i < o.len() {
            if o[i] == b'%' && i + 2 < o.len() {
                sortie.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap());
                i += 3;
            } else {
                sortie.push(o[i]);
                i += 1;
            }
        }
        String::from_utf8(sortie).unwrap()
    }

    pub async fn faux_s3() -> (String, Arc<FauxS3>) {
        let etat = Arc::new(FauxS3::default());
        let app = Router::new().fallback(traiter).with_state(etat.clone());
        let ecoute = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let adresse = ecoute.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(ecoute, app).await.unwrap() });
        (format!("http://{adresse}"), etat)
    }

    pub fn config(endpoint: &str, secret: &str, bucket: &str) -> ConfigS3 {
        ConfigS3 {
            endpoint: endpoint.to_string(),
            region: "gra".into(),
            bucket: bucket.into(),
            access_key_id: ACCES.into(),
            secret_access_key: Zeroizing::new(secret.to_string()),
        }
    }

    #[tokio::test]
    async fn s3_aller_retour_et_pagination() {
        let (url, etat) = faux_s3().await;
        let s = StockageS3::sans_tls(config(&url, SECRET, "seau")).unwrap();
        assert!(StockageS3::new(config(&url, SECRET, "seau")).is_err());
        for i in 0..5 {
            s.mettre(&format!("depot/blocs/a{i}"), vec![i; 10 + i as usize])
                .await
                .unwrap();
        }
        s.mettre("depot/clé spéciale+&", b"x".to_vec())
            .await
            .unwrap();
        s.mettre("autre/x", b"y".to_vec()).await.unwrap();
        assert_eq!(s.lire("depot/blocs/a3").await.unwrap(), Some(vec![3; 13]));
        assert_eq!(
            s.lire("depot/clé spéciale+&").await.unwrap(),
            Some(b"x".to_vec())
        );
        assert_eq!(s.lire("depot/absent").await.unwrap(), None);
        *etat.pages.lock().unwrap() = 0;
        let liste = s.lister("depot/").await.unwrap();
        assert_eq!(liste.len(), 6);
        assert!(*etat.pages.lock().unwrap() >= 3);
        assert_eq!(
            liste[0],
            Objet {
                cle: "depot/blocs/a0".into(),
                taille: 10
            }
        );
        assert!(liste.iter().any(|o| o.cle == "depot/clé spéciale+&"));
        s.supprimer("depot/blocs/a0").await.unwrap();
        s.supprimer("depot/blocs/a0").await.unwrap();
        assert_eq!(s.lire("depot/blocs/a0").await.unwrap(), None);
        assert_eq!(s.lister("depot/blocs/").await.unwrap().len(), 4);
        assert_eq!(s.lister("rien/").await.unwrap(), vec![]);
    }

    #[tokio::test]
    async fn s3_refus_et_bucket_absent_sans_secret() {
        let (url, _) = faux_s3().await;
        let s = StockageS3::sans_tls(config(&url, "mauvais-secret-xyz", "seau")).unwrap();
        for e in [
            s.mettre("k", b"v".to_vec()).await.unwrap_err(),
            s.lire("k").await.unwrap_err(),
            s.lister("").await.unwrap_err(),
        ] {
            assert_eq!(e, ErreurStockage::Refuse("SignatureDoesNotMatch".into()));
            assert!(!e.to_string().contains("mauvais-secret-xyz"));
        }
        let s = StockageS3::sans_tls(config(&url, SECRET, "autre-seau")).unwrap();
        assert_eq!(
            s.lire("k").await.unwrap_err(),
            ErreurStockage::Introuvable("NoSuchBucket".into())
        );
        assert!(matches!(
            s.lister("").await.unwrap_err(),
            ErreurStockage::Introuvable(_)
        ));
    }

    #[tokio::test]
    async fn memoire() {
        let s = StockageMemoire::new();
        s.mettre("a/1", vec![1]).await.unwrap();
        s.mettre("a/2", vec![1, 2]).await.unwrap();
        s.mettre("b/1", vec![]).await.unwrap();
        assert_eq!(s.lister("a/").await.unwrap().len(), 2);
        assert_eq!(s.lire("a/2").await.unwrap(), Some(vec![1, 2]));
        s.supprimer("a/2").await.unwrap();
        assert_eq!(s.lire("a/2").await.unwrap(), None);
        assert_eq!(s.lister("").await.unwrap().len(), 2);
    }
}
