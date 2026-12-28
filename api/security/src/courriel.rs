use std::time::Duration;

use anyhow::Context;
use lettre::{
    Address, AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Mailbox, header::ContentType},
};

use crate::settings::Smtp;

#[derive(Clone)]
pub struct Courriel {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    de: Mailbox,
}

pub fn adresse_valide(brute: &str) -> Option<String> {
    let adresse = brute.trim().to_lowercase();
    let a: Address = adresse.parse().ok()?;
    (adresse.len() <= 254 && a.domain().contains('.')).then_some(adresse)
}

impl Courriel {
    pub fn depuis(reglages: &Smtp) -> Option<Self> {
        if reglages.url.is_empty() {
            tracing::info!("SMTP absent : changement d'adresse e-mail désactivé");
            return None;
        }
        let ouvrir = || -> anyhow::Result<Self> {
            Ok(Self {
                transport: AsyncSmtpTransport::<Tokio1Executor>::from_url(&reglages.url)?
                    .timeout(Some(Duration::from_secs(10)))
                    .build(),
                de: reglages.from.parse().context("GATEWAY__SMTP__FROM")?,
            })
        };
        ouvrir()
            .inspect_err(|e| {
                tracing::error!("SMTP invalide, changement d'adresse e-mail désactivé: {e:#}")
            })
            .ok()
    }

    pub async fn envoyer_code(&self, adresse: &str, code: &str) -> anyhow::Result<()> {
        let message = Message::builder()
            .from(self.de.clone())
            .to(Mailbox::new(None, adresse.parse()?))
            .subject(format!("{code} : ton code pour changer d'adresse e-mail"))
            .header(ContentType::TEXT_PLAIN)
            .body(format!(
                "Bonjour,\n\nPour utiliser cette adresse avec ton compte plbls.fr, saisis ce code dans Paramètres > Compte :\n\n{code}\n\nIl est valable 10 minutes. Si tu n'as rien demandé, ignore ce message : rien ne changera.\n\nplbls.fr\n"
            ))?;
        self.transport.send(message).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adresses() {
        assert_eq!(
            adresse_valide(" Alice@Exemple.fr ").as_deref(),
            Some("alice@exemple.fr")
        );
        for a in [
            "",
            "alice",
            "alice@",
            "@x.fr",
            "alice@local",
            "a@x.fr, b@x.fr",
            "a@x.fr\r\nBcc: b@x.fr",
        ] {
            assert_eq!(adresse_valide(a), None, "{a:?}");
        }
    }

    #[test]
    fn smtp_absent_ou_invalide_desactive() {
        let s = |url: &str, from: &str| Smtp {
            url: url.into(),
            from: from.into(),
        };
        assert!(Courriel::depuis(&s("", "a@x.fr")).is_none());
        assert!(Courriel::depuis(&s("ftp://x", "a@x.fr")).is_none());
        assert!(Courriel::depuis(&s("smtps://u:p@x.fr", "pas une adresse")).is_none());
        assert!(Courriel::depuis(&s("smtps://u:p@x.fr", "plbls.fr <a@x.fr>")).is_some());
    }
}
