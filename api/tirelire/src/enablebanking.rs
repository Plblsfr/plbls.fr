use std::time::Duration;

use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{DateTime, NaiveDate, Utc};
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const URL_PUBLIQUE: &str = "https://api.enablebanking.com";
pub const DUREE_JETON: i64 = 3600;
pub const DELAI: Duration = Duration::from_secs(30);
pub const PAGES_MAX: usize = 50;

#[derive(Clone)]
pub struct EnableBanking {
    url: String,
    app: String,
    cle: EncodingKey,
    http: reqwest::Client,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Panne {
    Session(String),
    Limite,
    Refus(u16, String),
    Reseau,
    Illisible,
}

impl Panne {
    pub fn code(&self) -> String {
        match self {
            Panne::Session(c) => c.to_ascii_lowercase(),
            Panne::Limite => "rate_limited".into(),
            Panne::Refus(_, c) if !c.is_empty() => c.to_ascii_lowercase(),
            Panne::Refus(s, _) => format!("http_{s}"),
            Panne::Reseau => "unreachable".into(),
            Panne::Illisible => "unreadable".into(),
        }
    }
}

const FIN_DE_SESSION: [&str; 4] = [
    "EXPIRED_SESSION",
    "REVOKED_SESSION",
    "CLOSED_SESSION",
    "SESSION_DOES_NOT_EXIST",
];

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Aspsp {
    pub name: String,
    pub country: String,
    #[serde(default)]
    pub logo: Option<String>,
    #[serde(default)]
    pub bic: Option<String>,
    #[serde(default)]
    pub maximum_consent_validity: Option<i64>,
    #[serde(default)]
    pub psu_types: Vec<String>,
    #[serde(default)]
    pub beta: bool,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Identifiant {
    #[serde(default)]
    pub iban: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Servicer {
    #[serde(default)]
    pub bic_fi: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CompteSession {
    pub uid: String,
    #[serde(default)]
    pub account_id: Identifiant,
    #[serde(default)]
    pub account_servicer: Option<Servicer>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub details: Option<String>,
    #[serde(default)]
    pub product: Option<String>,
    #[serde(default)]
    pub currency: Option<String>,
    #[serde(default)]
    pub cash_account_type: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Acces {
    pub valid_until: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Session {
    pub session_id: String,
    #[serde(default)]
    pub accounts: Vec<CompteSession>,
    pub aspsp: Aspsp,
    pub access: Acces,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Montant {
    pub amount: String,
    #[serde(default)]
    pub currency: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Partie {
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct CodeOperation {
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub sub_code: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Transaction {
    #[serde(default)]
    pub entry_reference: Option<String>,
    #[serde(default)]
    pub merchant_category_code: Option<String>,
    pub transaction_amount: Montant,
    #[serde(default)]
    pub creditor: Option<Partie>,
    #[serde(default)]
    pub creditor_account: Option<Identifiant>,
    #[serde(default)]
    pub debtor: Option<Partie>,
    #[serde(default)]
    pub debtor_account: Option<Identifiant>,
    #[serde(default)]
    pub bank_transaction_code: Option<CodeOperation>,
    pub credit_debit_indicator: String,
    pub status: String,
    #[serde(default)]
    pub booking_date: Option<NaiveDate>,
    #[serde(default)]
    pub value_date: Option<NaiveDate>,
    #[serde(default)]
    pub transaction_date: Option<NaiveDate>,
    #[serde(default)]
    pub remittance_information: Vec<String>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PageTransactions {
    #[serde(default)]
    pub transactions: Vec<Transaction>,
    #[serde(default)]
    pub continuation_key: Option<String>,
}

#[derive(Serialize)]
struct Revendications {
    iss: &'static str,
    aud: &'static str,
    iat: i64,
    exp: i64,
}

pub fn cle_privee(texte: &str) -> Result<EncodingKey, String> {
    let texte = texte.trim();
    let pem = if texte.contains("-----BEGIN") {
        texte.replace("\\n", "\n")
    } else {
        let octets = STANDARD
            .decode(texte.split_whitespace().collect::<String>())
            .map_err(|_| "TIRELIRE_ENABLEBANKING_KEY : ni PEM ni base64".to_string())?;
        String::from_utf8(octets)
            .map_err(|_| "TIRELIRE_ENABLEBANKING_KEY : PEM en base64 illisible".to_string())?
    };
    EncodingKey::from_rsa_pem(pem.as_bytes())
        .map_err(|_| "TIRELIRE_ENABLEBANKING_KEY : clé RSA illisible".to_string())
}

fn code_d_erreur(corps: &[u8]) -> String {
    serde_json::from_slice::<Value>(corps)
        .ok()
        .and_then(|v| v["error"].as_str().map(str::to_string))
        .unwrap_or_default()
}

impl EnableBanking {
    pub fn new(url: &str, app: &str, cle: EncodingKey) -> Self {
        Self {
            url: url.trim_end_matches('/').to_string(),
            app: app.to_string(),
            cle,
            http: commun::http::client(DELAI),
        }
    }

    pub fn jeton(&self, maintenant: i64) -> Result<String, Panne> {
        let mut entete = Header::new(Algorithm::RS256);
        entete.typ = Some("JWT".into());
        entete.kid = Some(self.app.clone());
        let corps = Revendications {
            iss: "enablebanking.com",
            aud: "api.enablebanking.com",
            iat: maintenant,
            exp: maintenant + DUREE_JETON,
        };
        encode(&entete, &corps, &self.cle).map_err(|_| Panne::Illisible)
    }

    async fn appeler<T: serde::de::DeserializeOwned>(
        &self,
        methode: reqwest::Method,
        chemin: &str,
        requete: &[(&str, String)],
        corps: Option<&Value>,
    ) -> Result<T, Panne> {
        let jeton = self.jeton(Utc::now().timestamp())?;
        let mut r = self
            .http
            .request(methode, format!("{}{chemin}", self.url))
            .bearer_auth(jeton)
            .header("accept", "application/json");
        if !requete.is_empty() {
            r = r.query(requete);
        }
        if let Some(c) = corps {
            r = r.json(c);
        }
        let reponse = r.send().await.map_err(|_| Panne::Reseau)?;
        let statut = reponse.status().as_u16();
        let octets = reponse.bytes().await.map_err(|_| Panne::Reseau)?;
        if (200..300).contains(&statut) {
            return serde_json::from_slice(&octets).map_err(|_| Panne::Illisible);
        }
        let code = code_d_erreur(&octets);
        if FIN_DE_SESSION.contains(&code.as_str()) {
            return Err(Panne::Session(code));
        }
        if statut == 429 || code == "ASPSP_RATE_LIMIT_EXCEEDED" {
            return Err(Panne::Limite);
        }
        Err(Panne::Refus(statut, code))
    }

    pub async fn banques(&self, pays: &str) -> Result<Vec<Aspsp>, Panne> {
        #[derive(Deserialize)]
        struct Liste {
            aspsps: Vec<Aspsp>,
        }
        let l: Liste = self
            .appeler(
                reqwest::Method::GET,
                "/aspsps",
                &[
                    ("country", pays.to_string()),
                    ("psu_type", "personal".into()),
                    ("service", "AIS".into()),
                ],
                None,
            )
            .await?;
        Ok(l.aspsps)
    }

    pub async fn autoriser(
        &self,
        banque: &str,
        pays: &str,
        valide_jusqu_au: DateTime<Utc>,
        etat: &str,
        retour: &str,
    ) -> Result<String, Panne> {
        #[derive(Deserialize)]
        struct Lien {
            url: String,
        }
        let corps = json!({
            "access": {
                "valid_until": valide_jusqu_au.to_rfc3339_opts(chrono::SecondsFormat::Secs, false),
                "balances": true,
                "transactions": true,
            },
            "aspsp": { "name": banque, "country": pays },
            "state": etat,
            "redirect_url": retour,
            "psu_type": "personal",
            "language": "fr",
        });
        let l: Lien = self
            .appeler(reqwest::Method::POST, "/auth", &[], Some(&corps))
            .await?;
        Ok(l.url)
    }

    pub async fn ouvrir(&self, code: &str) -> Result<Session, Panne> {
        self.appeler(
            reqwest::Method::POST,
            "/sessions",
            &[],
            Some(&json!({ "code": code })),
        )
        .await
    }

    pub async fn fermer(&self, session: &str) -> Result<(), Panne> {
        let _: Value = self
            .appeler(
                reqwest::Method::DELETE,
                &format!("/sessions/{session}"),
                &[],
                None,
            )
            .await?;
        Ok(())
    }

    pub async fn transactions(
        &self,
        compte: &str,
        depuis: Option<NaiveDate>,
    ) -> Result<Vec<Transaction>, Panne> {
        let mut toutes = Vec::new();
        let mut suite: Option<String> = None;
        for _ in 0..PAGES_MAX {
            let mut requete: Vec<(&str, String)> = Vec::new();
            match depuis {
                Some(d) => requete.push(("date_from", d.to_string())),
                None => requete.push(("strategy", "longest".into())),
            }
            if let Some(c) = &suite {
                requete.push(("continuation_key", c.clone()));
            }
            let page: PageTransactions = self
                .appeler(
                    reqwest::Method::GET,
                    &format!("/accounts/{compte}/transactions"),
                    &requete,
                    None,
                )
                .await?;
            toutes.extend(page.transactions);
            match page.continuation_key.filter(|c| !c.is_empty()) {
                Some(c) => suite = Some(c),
                None => return Ok(toutes),
            }
        }
        Ok(toutes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panne_codee() {
        assert_eq!(
            Panne::Session("EXPIRED_SESSION".into()).code(),
            "expired_session"
        );
        assert_eq!(Panne::Limite.code(), "rate_limited");
        assert_eq!(Panne::Refus(500, String::new()).code(), "http_500");
        assert_eq!(
            Panne::Refus(400, "WRONG_AUTHORIZATION_CODE".into()).code(),
            "wrong_authorization_code"
        );
    }

    #[test]
    fn cle_refusee_si_illisible() {
        assert!(cle_privee("pas une clé").is_err());
        assert!(
            cle_privee("-----BEGIN PRIVATE KEY-----\\nAAAA\\n-----END PRIVATE KEY-----").is_err()
        );
    }

    #[test]
    fn transaction_minimale_lue() {
        let t: Transaction = serde_json::from_value(json!({
            "transaction_amount": { "amount": "12.30", "currency": "EUR" },
            "credit_debit_indicator": "DBIT",
            "status": "BOOK",
            "booking_date": "2025-03-04",
            "remittance_information": ["CARTE 02/03 BOULANGERIE RENNES"],
        }))
        .unwrap();
        assert_eq!(t.transaction_amount.amount, "12.30");
        assert_eq!(t.booking_date, NaiveDate::from_ymd_opt(2025, 3, 4));
    }
}
