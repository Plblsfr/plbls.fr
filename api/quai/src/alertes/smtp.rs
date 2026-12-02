use std::{fmt, sync::Arc, time::Duration};

use base64::Engine;
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader},
    net::TcpStream,
};
use tokio_rustls::{
    TlsConnector,
    rustls::{ClientConfig, RootCertStore, crypto::ring, pki_types::ServerName},
};
use zeroize::Zeroizing;

pub const DELAI: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Securite {
    StartTls,
    Tls,
    Aucune,
}

impl Securite {
    pub fn lire(v: &str) -> Option<Self> {
        match v {
            "starttls" => Some(Securite::StartTls),
            "tls" => Some(Securite::Tls),
            "none" => Some(Securite::Aucune),
            _ => None,
        }
    }

    pub fn port(self) -> u16 {
        match self {
            Securite::StartTls => 587,
            Securite::Tls => 465,
            Securite::Aucune => 25,
        }
    }
}

#[derive(Clone)]
pub struct Smtp {
    pub hote: String,
    pub port: u16,
    pub securite: Securite,
    pub utilisateur: Option<String>,
    pub mot_de_passe: Option<Zeroizing<String>>,
    pub expediteur: String,
}

impl fmt::Debug for Smtp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Smtp")
            .field("hote", &self.hote)
            .field("port", &self.port)
            .field("securite", &self.securite)
            .field("utilisateur", &self.utilisateur)
            .field("mot_de_passe", &self.mot_de_passe.as_ref().map(|_| "***"))
            .field("expediteur", &self.expediteur)
            .finish()
    }
}

fn connecteur() -> Result<TlsConnector, String> {
    let mut racines = RootCertStore::empty();
    racines.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let c = ClientConfig::builder_with_provider(Arc::new(ring::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("TLS : {e}"))?
        .with_root_certificates(racines)
        .with_no_client_auth();
    Ok(TlsConnector::from(Arc::new(c)))
}

async fn reponse<S: AsyncRead + Unpin>(f: &mut BufReader<S>) -> Result<(u16, String), String> {
    let mut tout = String::new();
    loop {
        let mut l = String::new();
        let n = f
            .read_line(&mut l)
            .await
            .map_err(|e| format!("SMTP : lecture ({e})"))?;
        if n == 0 || l.len() < 4 || l.len() > 2048 {
            return Err("SMTP : réponse invalide du serveur".into());
        }
        let code: u16 = l[..3]
            .parse()
            .map_err(|_| "SMTP : réponse invalide du serveur".to_string())?;
        tout.push_str(l[4..].trim_end());
        tout.push('\n');
        if l.as_bytes()[3] != b'-' {
            return Ok((code, tout));
        }
    }
}

async fn attendre<S: AsyncRead + Unpin>(
    f: &mut BufReader<S>,
    attendus: &[u16],
    quoi: &str,
) -> Result<String, String> {
    let (code, texte) = reponse(f).await?;
    if !attendus.contains(&code) {
        let texte: String = texte.trim().chars().take(200).collect();
        return Err(format!("SMTP : {quoi} refusé ({code} {texte})"));
    }
    Ok(texte)
}

async fn commande<S: AsyncRead + AsyncWrite + Unpin>(
    f: &mut BufReader<S>,
    ligne: &str,
    attendus: &[u16],
    quoi: &str,
) -> Result<String, String> {
    f.write_all(format!("{ligne}\r\n").as_bytes())
        .await
        .map_err(|e| format!("SMTP : écriture ({e})"))?;
    f.flush()
        .await
        .map_err(|e| format!("SMTP : écriture ({e})"))?;
    attendre(f, attendus, quoi).await
}

fn domaine(adresse: &str) -> &str {
    adresse
        .rsplit_once('@')
        .map(|(_, d)| d)
        .unwrap_or("localhost")
}

async fn livrer<S: AsyncRead + AsyncWrite + Unpin>(
    f: &mut BufReader<S>,
    s: &Smtp,
    chiffre: bool,
    a: &[String],
    message: &str,
) -> Result<(), String> {
    if let Some(u) = &s.utilisateur {
        if !chiffre {
            return Err("SMTP : authentification refusée sans TLS (QUAI_SMTP_TLS)".into());
        }
        let mdp = s
            .mot_de_passe
            .as_deref()
            .map(String::as_str)
            .unwrap_or_default();
        let jeton = Zeroizing::new(
            base64::engine::general_purpose::STANDARD.encode(format!("\0{u}\0{mdp}")),
        );
        commande(f, &format!("AUTH PLAIN {}", jeton.as_str()), &[235], "AUTH").await?;
    }
    commande(
        f,
        &format!("MAIL FROM:<{}>", s.expediteur),
        &[250],
        "MAIL FROM",
    )
    .await?;
    for d in a {
        commande(f, &format!("RCPT TO:<{d}>"), &[250, 251], "RCPT TO").await?;
    }
    commande(f, "DATA", &[354], "DATA").await?;
    let mut corps = String::with_capacity(message.len() + 8);
    for l in message.split("\r\n") {
        if l.starts_with('.') {
            corps.push('.');
        }
        corps.push_str(l);
        corps.push_str("\r\n");
    }
    corps.push_str(".\r\n");
    f.write_all(corps.as_bytes())
        .await
        .map_err(|e| format!("SMTP : écriture ({e})"))?;
    f.flush()
        .await
        .map_err(|e| format!("SMTP : écriture ({e})"))?;
    attendre(f, &[250], "message").await?;
    let _ = commande(f, "QUIT", &[221], "QUIT").await;
    Ok(())
}

async fn ehlo<S: AsyncRead + AsyncWrite + Unpin>(
    f: &mut BufReader<S>,
    s: &Smtp,
) -> Result<String, String> {
    commande(
        f,
        &format!("EHLO {}", domaine(&s.expediteur)),
        &[250],
        "EHLO",
    )
    .await
}

async fn deroule(s: &Smtp, a: &[String], message: &str) -> Result<(), String> {
    let tcp = TcpStream::connect((s.hote.as_str(), s.port))
        .await
        .map_err(|e| format!("SMTP : connexion à {}:{} impossible ({e})", s.hote, s.port))?;
    let nom = || {
        ServerName::try_from(s.hote.clone())
            .map_err(|_| format!("SMTP : nom d'hôte invalide ({})", s.hote))
    };
    match s.securite {
        Securite::Tls => {
            let tls = connecteur()?
                .connect(nom()?, tcp)
                .await
                .map_err(|e| format!("SMTP : TLS ({e})"))?;
            let mut f = BufReader::new(tls);
            attendre(&mut f, &[220], "accueil").await?;
            ehlo(&mut f, s).await?;
            livrer(&mut f, s, true, a, message).await
        }
        Securite::StartTls | Securite::Aucune => {
            let mut f = BufReader::new(tcp);
            attendre(&mut f, &[220], "accueil").await?;
            let capacites = ehlo(&mut f, s).await?;
            if s.securite == Securite::Aucune {
                return livrer(&mut f, s, false, a, message).await;
            }
            if !capacites
                .lines()
                .any(|l| l.trim().eq_ignore_ascii_case("STARTTLS"))
            {
                return Err("SMTP : le serveur ne propose pas STARTTLS".into());
            }
            commande(&mut f, "STARTTLS", &[220], "STARTTLS").await?;
            let tls = connecteur()?
                .connect(nom()?, f.into_inner())
                .await
                .map_err(|e| format!("SMTP : TLS ({e})"))?;
            let mut f = BufReader::new(tls);
            ehlo(&mut f, s).await?;
            livrer(&mut f, s, true, a, message).await
        }
    }
}

fn entete_encode(texte: &str) -> String {
    if texte.is_ascii() {
        return texte.to_string();
    }
    format!(
        "=?UTF-8?B?{}?=",
        base64::engine::general_purpose::STANDARD.encode(texte)
    )
}

pub fn message(
    s: &Smtp,
    a: &[String],
    sujet: &str,
    corps: &str,
    le: chrono::DateTime<chrono::Utc>,
) -> String {
    let sujet: String = sujet
        .chars()
        .filter(|c| !c.is_control())
        .take(200)
        .collect();
    let b64 = base64::engine::general_purpose::STANDARD.encode(corps.replace('\n', "\r\n"));
    let lignes: Vec<&str> = b64
        .as_bytes()
        .chunks(76)
        .map(|c| std::str::from_utf8(c).unwrap_or_default())
        .collect();
    format!(
        "From: Quai <{de}>\r\nTo: {a}\r\nSubject: {sujet}\r\nDate: {date}\r\nMessage-ID: <quai.{id}@{dom}>\r\nMIME-Version: 1.0\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: base64\r\nAuto-Submitted: auto-generated\r\n\r\n{corps}",
        de = s.expediteur,
        a = a.join(", "),
        sujet = entete_encode(&sujet),
        date = le.to_rfc2822(),
        id = le.timestamp_nanos_opt().unwrap_or_default(),
        dom = domaine(&s.expediteur),
        corps = lignes.join("\r\n"),
    )
}

pub async fn envoyer(s: &Smtp, a: &[String], sujet: &str, corps: &str) -> Result<(), String> {
    let m = message(s, a, sujet, corps, chrono::Utc::now());
    tokio::time::timeout(DELAI, deroule(s, a, &m))
        .await
        .map_err(|_| format!("SMTP : délai dépassé ({} s)", DELAI.as_secs()))?
}
