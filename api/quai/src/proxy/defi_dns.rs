use std::{path::PathBuf, time::Duration};

use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::UnixStream,
};

use super::acme::{DefiDns, Fut};

pub const PROPAGATION: Duration = Duration::from_secs(15);
const DELAI_CONNEXION: Duration = Duration::from_secs(2);
const DELAI_REPONSE: Duration = Duration::from_secs(60);

pub struct DefiDnsQuai {
    socket: PathBuf,
    propagation: Duration,
}

impl DefiDnsQuai {
    pub fn new(socket: impl Into<PathBuf>, propagation: Duration) -> Self {
        Self {
            socket: socket.into(),
            propagation,
        }
    }

    async fn envoyer(&self, commande: Value) -> Result<(), String> {
        let mut flux = tokio::time::timeout(DELAI_CONNEXION, UnixStream::connect(&self.socket))
            .await
            .map_err(|_| "Quai injoignable : délai de connexion dépassé".to_string())?
            .map_err(|e| format!("Quai injoignable ({}) : {e}", self.socket.display()))?;
        let mut texte = commande.to_string();
        texte.push('\n');
        flux.write_all(texte.as_bytes())
            .await
            .map_err(|e| format!("Quai injoignable : {e}"))?;
        let mut ligne = String::new();
        tokio::time::timeout(DELAI_REPONSE, BufReader::new(flux).read_line(&mut ligne))
            .await
            .map_err(|_| "Quai ne répond pas dans le délai".to_string())?
            .map_err(|e| format!("Quai injoignable : {e}"))?;
        let v: Value =
            serde_json::from_str(&ligne).map_err(|e| format!("réponse de Quai illisible : {e}"))?;
        if v["ok"] != json!(true) {
            return Err(format!(
                "Quai refuse : {}",
                v["error"].as_str().unwrap_or("erreur inconnue")
            ));
        }
        Ok(())
    }
}

impl DefiDns for DefiDnsQuai {
    fn publier<'a>(&'a self, nom: &'a str, valeur: &'a str) -> Fut<'a, ()> {
        Box::pin(async move {
            self.envoyer(json!({"command": "publish", "name": nom, "value": valeur}))
                .await?;
            tokio::time::sleep(self.propagation).await;
            Ok(())
        })
    }

    fn retirer<'a>(&'a self, nom: &'a str) -> Fut<'a, ()> {
        Box::pin(async move {
            self.envoyer(json!({"command": "retire", "name": nom}))
                .await
        })
    }
}
