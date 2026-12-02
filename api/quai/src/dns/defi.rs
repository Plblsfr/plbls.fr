use std::{os::unix::fs::PermissionsExt, path::Path, time::Duration};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::{UnixListener, UnixStream},
    task::JoinHandle,
};

use super::{
    MARQUEUR, Nouveau,
    depot::{self, GenreGere},
    exiger,
    service::TTL_DEFI,
    zone_de,
};
use crate::{etat::AppState, http::Erreur};

pub const PREFIXE: &str = "_acme-challenge.";
pub const TAILLE_VALEUR: usize = 43;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum CommandeDns {
    Publish { name: String, value: String },
    Retire { name: String },
}

pub fn nom_valide(nom: &str) -> bool {
    nom.strip_prefix(PREFIXE)
        .is_some_and(crate::proxy::route::domaine_valide)
}

pub fn valeur_valide(v: &str) -> bool {
    v.len() == TAILLE_VALEUR
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn refus(m: impl Into<String>) -> Erreur {
    Erreur::invalide(m)
}

fn verifier_nom(nom: &str) -> Result<(), Erreur> {
    if nom_valide(nom) {
        Ok(())
    } else {
        Err(refus(format!(
            "nom refusé : « {PREFIXE}<domaine> » attendu ({nom})"
        )))
    }
}

pub async fn publier(state: &AppState, nom: &str, valeur: &str) -> Result<(), Erreur> {
    verifier_nom(nom)?;
    if !valeur_valide(valeur) {
        return Err(refus(format!(
            "valeur refusée : {TAILLE_VALEUR} caractères base64url attendus"
        )));
    }
    let f = exiger(state).await?;
    let zones = f.zones().await?;
    let zone = zone_de(&zones, nom)
        .ok_or_else(|| refus(format!("aucune zone ne couvre {nom}")))?
        .clone();
    let e = f
        .creer(
            &zone.id,
            &Nouveau {
                genre: super::Genre::Txt,
                nom: nom.to_string(),
                contenu: valeur.to_string(),
                proxied: None,
                ttl: TTL_DEFI,
                commentaire: Some(MARQUEUR.to_string()),
            },
        )
        .await?;
    depot::marquer(state.base(), &zone.id, &e, GenreGere::Acme, false).await?;
    tracing::info!("DNS-01 : TXT {nom} publié ({})", zone.nom);
    Ok(())
}

pub async fn retirer(state: &AppState, nom: &str) -> Result<usize, Erreur> {
    verifier_nom(nom)?;
    let geres: Vec<_> = depot::par_nom(state.base(), nom)
        .await?
        .into_iter()
        .filter(|g| g.genre == GenreGere::Acme)
        .collect();
    if geres.is_empty() {
        return Ok(0);
    }
    let f = exiger(state).await?;
    for g in &geres {
        let present = f
            .enregistrements(&g.zone_id)
            .await?
            .iter()
            .any(|e| e.id == g.enregistrement_id);
        if present {
            f.supprimer(&g.zone_id, &g.enregistrement_id).await?;
        }
        depot::oublier(state.base(), &g.zone_id, &g.enregistrement_id).await?;
    }
    tracing::info!(
        "DNS-01 : TXT {nom} retiré ({} enregistrement(s))",
        geres.len()
    );
    Ok(geres.len())
}

pub async fn traiter(state: &AppState, c: CommandeDns) -> Value {
    let r = match &c {
        CommandeDns::Publish { name, value } => publier(state, name, value).await,
        CommandeDns::Retire { name } => retirer(state, name).await.map(|_| ()),
    };
    match r {
        Ok(()) => json!({"ok": true}),
        Err(e) => {
            tracing::warn!("DNS-01 : commande refusée : {}", e.message);
            json!({"ok": false, "error": e.message})
        }
    }
}

async fn session(flux: UnixStream, state: AppState) {
    let (lecture, mut ecriture) = flux.into_split();
    let mut lignes = BufReader::new(lecture).lines();
    while let Ok(Some(l)) = lignes.next_line().await {
        let reponse = match serde_json::from_str::<CommandeDns>(&l) {
            Ok(c) => traiter(&state, c).await,
            Err(e) => json!({"ok": false, "error": format!("commande illisible : {e}")}),
        };
        let mut texte = reponse.to_string();
        texte.push('\n');
        if ecriture.write_all(texte.as_bytes()).await.is_err() {
            return;
        }
    }
}

pub fn ecouter(chemin: &Path, state: AppState) -> std::io::Result<JoinHandle<()>> {
    if chemin.exists() {
        std::fs::remove_file(chemin)?;
    }
    let l = UnixListener::bind(chemin)?;
    std::fs::set_permissions(chemin, std::fs::Permissions::from_mode(0o660))?;
    Ok(tokio::spawn(async move {
        loop {
            match l.accept().await {
                Ok((flux, _)) => {
                    tokio::spawn(session(flux, state.clone()));
                }
                Err(e) => {
                    tracing::warn!("socket DNS-01 : {e}");
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            }
        }
    }))
}
