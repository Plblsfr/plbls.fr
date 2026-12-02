use std::collections::BTreeMap;

use axum::extract::{Path, State};
use serde::Serialize;
use serde_json::json;
use sqlx::{SqliteConnection, SqlitePool};

use crate::{
    etat::AppState,
    garde::Personne,
    http::{Erreur, Reponse, ok},
    journal,
    moteur::est_gere,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Genre {
    Volume,
    Reseau,
}

impl Genre {
    pub fn texte(self) -> &'static str {
        match self {
            Genre::Volume => "volume",
            Genre::Reseau => "reseau",
        }
    }

    fn cible(self) -> &'static str {
        match self {
            Genre::Volume => "volume",
            Genre::Reseau => "network",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Auteur {
    pub sub: String,
    #[serde(rename = "name")]
    pub nom: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Adoption {
    #[serde(rename = "at")]
    pub le: String,
    #[serde(rename = "by")]
    pub par: Auteur,
    #[serde(rename = "released_at")]
    pub libere_le: Option<String>,
}

impl Adoption {
    pub fn protege(&self) -> bool {
        self.libere_le.is_none()
    }
}

pub type Adoptions = BTreeMap<String, Adoption>;

pub async fn adopter_sur(
    c: &mut SqliteConnection,
    genre: Genre,
    nom: &str,
    p: &Personne,
) -> Result<(), Erreur> {
    sqlx::query(
        "INSERT INTO ressources_adoptees (genre, nom, adopte_le, sub, par) VALUES (?, ?, ?, ?, ?)
         ON CONFLICT (genre, nom) DO UPDATE SET libere_le = NULL",
    )
    .bind(genre.texte())
    .bind(nom)
    .bind(chrono::Utc::now().to_rfc3339())
    .bind(p.sub())
    .bind(&p.identite.nom)
    .execute(c)
    .await?;
    Ok(())
}

pub async fn lister(base: &SqlitePool, genre: Genre) -> Result<Adoptions, Erreur> {
    let lignes: Vec<(String, String, String, String, Option<String>)> = sqlx::query_as(
        "SELECT nom, adopte_le, sub, par, libere_le FROM ressources_adoptees WHERE genre = ?",
    )
    .bind(genre.texte())
    .fetch_all(base)
    .await?;
    Ok(lignes
        .into_iter()
        .map(|(nom, le, sub, par, libere_le)| {
            (
                nom,
                Adoption {
                    le,
                    par: Auteur { sub, nom: par },
                    libere_le,
                },
            )
        })
        .collect())
}

pub async fn lire(base: &SqlitePool, genre: Genre, nom: &str) -> Result<Option<Adoption>, Erreur> {
    Ok(lister(base, genre).await?.remove(nom))
}

pub async fn oublier(base: &SqlitePool, genre: Genre, nom: &str) -> Result<(), Erreur> {
    sqlx::query("DELETE FROM ressources_adoptees WHERE genre = ? AND nom = ?")
        .bind(genre.texte())
        .bind(nom)
        .execute(base)
        .await?;
    Ok(())
}

async fn liberer_en_base(base: &SqlitePool, genre: Genre, nom: &str) -> Result<(), Erreur> {
    sqlx::query(
        "UPDATE ressources_adoptees SET libere_le = ? WHERE genre = ? AND nom = ? AND libere_le IS NULL",
    )
    .bind(chrono::Utc::now().to_rfc3339())
    .bind(genre.texte())
    .bind(nom)
    .execute(base)
    .await?;
    Ok(())
}

async fn existante(state: &AppState, genre: Genre, nom: &str) -> Result<bool, Erreur> {
    let m = state.moteur();
    let labels = match genre {
        Genre::Volume => m
            .volumes()
            .await?
            .into_iter()
            .find(|v| v.nom == nom)
            .map(|v| v.labels),
        Genre::Reseau => m
            .reseaux()
            .await?
            .into_iter()
            .find(|r| r.nom == nom)
            .map(|r| r.labels),
    };
    let quoi = match genre {
        Genre::Volume => "volume",
        Genre::Reseau => "réseau",
    };
    let labels = labels.ok_or_else(|| Erreur::introuvable(format!("{quoi} {nom} inconnu")))?;
    Ok(est_gere(&labels))
}

async fn adopter(state: AppState, p: Personne, genre: Genre, nom: String) -> Reponse {
    let r = async {
        if existante(&state, genre, &nom).await? {
            return Err(Erreur::conflit(
                "already_managed",
                format!("{nom} est déjà étiqueté Quai : rien à adopter"),
            ));
        }
        let mut c = state.base().acquire().await?;
        adopter_sur(&mut c, genre, &nom, &p).await?;
        drop(c);
        lire(state.base(), genre, &nom)
            .await?
            .ok_or_else(Erreur::interne)
    }
    .await;
    journal::noter(
        state.base(),
        &p,
        &format!("{}.adopt", genre.cible()),
        &format!("{}:{nom}", genre.cible()),
        json!({}),
        &r,
    )
    .await;
    Ok(ok(&json!({ "name": nom, "adopted": r? })))
}

pub async fn adopter_volume(
    State(state): State<AppState>,
    p: Personne,
    Path(nom): Path<String>,
) -> Reponse {
    adopter(state, p, Genre::Volume, nom).await
}

pub async fn adopter_reseau(
    State(state): State<AppState>,
    p: Personne,
    Path(nom): Path<String>,
) -> Reponse {
    adopter(state, p, Genre::Reseau, nom).await
}

pub async fn liberer_volume(
    State(state): State<AppState>,
    p: Personne,
    Path(nom): Path<String>,
) -> Reponse {
    let r = async {
        existante(&state, Genre::Volume, &nom).await?;
        if lire(state.base(), Genre::Volume, &nom).await?.is_none() {
            return Err(Erreur::conflit(
                "not_adopted",
                format!("le volume {nom} n'est pas adopté"),
            ));
        }
        liberer_en_base(state.base(), Genre::Volume, &nom).await?;
        lire(state.base(), Genre::Volume, &nom)
            .await?
            .ok_or_else(Erreur::interne)
    }
    .await;
    journal::noter(
        state.base(),
        &p,
        "volume.release",
        &format!("volume:{nom}"),
        json!({}),
        &r,
    )
    .await;
    Ok(ok(&json!({ "name": nom, "adopted": r? })))
}
