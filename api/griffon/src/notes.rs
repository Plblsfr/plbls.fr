use axum::{
    body::Bytes,
    extract::{Path, State},
    http::StatusCode,
    response::Response,
};
use serde::Deserialize;
use serde_json::json;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    acces::{self, ECRITURE, PROPRIETAIRE},
    etat::AppState,
    garde::Personne,
    http::{bd, corps, cree, erreur, introuvable, json, ok, sans_contenu},
    markdown,
};

pub const APPAREIL_MAX: usize = 60;

#[derive(Deserialize)]
struct Creation {
    id: String,
    #[serde(default)]
    folder_id: Option<String>,
    #[serde(default)]
    title: String,
    #[serde(default)]
    content: String,
}

#[derive(Deserialize)]
struct Modification {
    title: String,
    content: String,
    folder_id: Option<String>,
    version: i32,
    #[serde(default)]
    device: Option<String>,
    #[serde(default)]
    merge: bool,
}

async fn inserer(
    c: &mut PgConnection,
    id: Uuid,
    proprietaire: &str,
    dossier: Option<Uuid>,
    titre: &str,
    contenu: &str,
    auteur: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO notes (id, proprietaire, dossier_id, titre, contenu, tags, liens, modifie_par)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(id)
    .bind(proprietaire)
    .bind(dossier)
    .bind(titre)
    .bind(contenu)
    .bind(markdown::tags(contenu))
    .bind(markdown::liens(contenu))
    .bind(auteur)
    .execute(c)
    .await
    .map(|_| ())
}

async fn destination(
    c: &mut PgConnection,
    p: &Personne,
    dossier: Option<Uuid>,
) -> Result<Result<String, Response>, sqlx::Error> {
    Ok(match dossier {
        Some(d) => acces::dossier_cible(c, p, d).await?.map(|x| x.proprietaire),
        None => Ok(p.sub().to_string()),
    })
}

pub async fn creer(State(state): State<AppState>, p: Personne, octets: Bytes) -> Response {
    match creer_(&state, &p, &octets).await {
        Ok(r) | Err(r) => r,
    }
}

async fn creer_(state: &AppState, p: &Personne, octets: &[u8]) -> Result<Response, Response> {
    let c: Creation = corps(octets, "corps attendu : {id, title, content, folder_id?}")?;
    let id = acces::id_corps(&c.id)?;
    let titre = acces::titre(&c.title)?;
    acces::contenu(&c.content)?;
    let dossier = c.folder_id.as_deref().map(acces::id_corps).transpose()?;
    let mut tx = acces::transaction(state.pool()).await.map_err(bd)?;
    if let Some(n) = acces::note(&mut tx, p, id).await.map_err(bd)? {
        return Ok(ok(&n));
    }
    let existe: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM notes WHERE id = $1)")
        .bind(id)
        .fetch_one(&mut *tx)
        .await
        .map_err(bd)?;
    if existe {
        return Err(erreur(
            StatusCode::CONFLICT,
            "id_taken",
            "identifiant déjà utilisé",
        ));
    }
    let proprietaire = destination(&mut tx, p, dossier).await.map_err(bd)??;
    inserer(
        &mut tx,
        id,
        &proprietaire,
        dossier,
        &titre,
        &c.content,
        p.sub(),
    )
    .await
    .map_err(bd)?;
    let n = acces::note(&mut tx, p, id)
        .await
        .map_err(bd)?
        .ok_or_else(introuvable)?;
    tx.commit().await.map_err(bd)?;
    Ok(cree(&n))
}

pub async fn lire(State(state): State<AppState>, p: Personne, Path(id): Path<String>) -> Response {
    let Ok(id) = acces::id_chemin(&id) else {
        return introuvable();
    };
    let mut c = match state.pool().acquire().await {
        Ok(c) => c,
        Err(e) => return bd(e),
    };
    match acces::note(&mut c, &p, id).await {
        Ok(Some(n)) => ok(&n),
        Ok(None) => introuvable(),
        Err(e) => bd(e),
    }
}

pub fn titre_de_copie(
    titre: &str,
    appareil: Option<&str>,
    quand: chrono::DateTime<chrono::Utc>,
) -> String {
    let appareil = appareil
        .map(|a| {
            a.trim()
                .chars()
                .filter(|c| !c.is_control())
                .take(APPAREIL_MAX)
                .collect::<String>()
        })
        .filter(|a| !a.is_empty());
    let date = quand.format("%Y-%m-%d %H:%M");
    let suffixe = match appareil {
        Some(a) => format!(" (conflit {a}, {date})"),
        None => format!(" (conflit, {date})"),
    };
    let titre = if titre.is_empty() {
        acces::SANS_TITRE
    } else {
        titre
    };
    let garde = acces::TITRE_MAX.saturating_sub(suffixe.chars().count());
    format!("{}{suffixe}", titre.chars().take(garde).collect::<String>())
}

pub async fn modifier(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    octets: Bytes,
) -> Response {
    match modifier_(&state, &p, &id, &octets).await {
        Ok(r) | Err(r) => r,
    }
}

async fn modifier_(
    state: &AppState,
    p: &Personne,
    id: &str,
    octets: &[u8],
) -> Result<Response, Response> {
    let id = acces::id_chemin(id)?;
    let m: Modification = corps(
        octets,
        "corps attendu : {title, content, folder_id, version, device?}",
    )?;
    let titre = acces::titre(&m.title)?;
    acces::contenu(&m.content)?;
    let dossier = m.folder_id.as_deref().map(acces::id_corps).transpose()?;
    let mut tx = acces::transaction(state.pool()).await.map_err(bd)?;
    let n = acces::note(&mut tx, p, id)
        .await
        .map_err(bd)?
        .ok_or_else(introuvable)?;
    if n.rang < ECRITURE {
        return Err(acces::interdit_ecriture());
    }
    if n.version != m.version || n.deleted_at.is_some() {
        if m.merge {
            return Err(json(
                StatusCode::CONFLICT,
                &json!({
                    "error": "conflict",
                    "message": "la note a changé ailleurs",
                    "note": n,
                }),
            ));
        }
        let copie = Uuid::new_v4();
        let (proprietaire, place) = match n.folder_id {
            Some(d) => match acces::dossier_cible(&mut tx, p, d).await.map_err(bd)? {
                Ok(c) => (c.proprietaire, Some(d)),
                Err(_) => (p.sub().to_string(), None),
            },
            None if n.rang == PROPRIETAIRE => (n.owner.clone(), None),
            None => (p.sub().to_string(), None),
        };
        let t = titre_de_copie(&titre, m.device.as_deref(), chrono::Utc::now());
        inserer(
            &mut tx,
            copie,
            &proprietaire,
            place,
            &t,
            &m.content,
            p.sub(),
        )
        .await
        .map_err(bd)?;
        let copie = acces::note(&mut tx, p, copie)
            .await
            .map_err(bd)?
            .ok_or_else(introuvable)?;
        tx.commit().await.map_err(bd)?;
        return Err(json(
            StatusCode::CONFLICT,
            &json!({
                "error": "conflict",
                "message": "la note a changé ailleurs : tes modifications sont dans une copie",
                "note": n,
                "copy": copie,
            }),
        ));
    }
    if dossier != n.folder_id {
        match dossier {
            None if n.rang < PROPRIETAIRE => return Err(acces::reserve_au_proprietaire()),
            None => {}
            Some(d) => {
                let c = acces::dossier_cible(&mut tx, p, d).await.map_err(bd)??;
                if c.proprietaire != n.owner {
                    return Err(crate::http::invalide(
                        "déplacement vers les dossiers d'une autre personne impossible",
                    ));
                }
            }
        }
    }
    sqlx::query(
        "UPDATE notes SET titre = $2, contenu = $3, dossier_id = $4, tags = $5, liens = $6,
             version = version + 1, revision = nextval('revisions'), modifie_par = $7, modifie_le = now()
         WHERE id = $1",
    )
    .bind(id)
    .bind(&titre)
    .bind(&m.content)
    .bind(dossier)
    .bind(markdown::tags(&m.content))
    .bind(markdown::liens(&m.content))
    .bind(p.sub())
    .execute(&mut *tx)
    .await
    .map_err(bd)?;
    let n = acces::note(&mut tx, p, id)
        .await
        .map_err(bd)?
        .ok_or_else(introuvable)?;
    tx.commit().await.map_err(bd)?;
    Ok(ok(&n))
}

pub async fn supprimer(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
) -> Response {
    match supprimer_(&state, &p, &id).await {
        Ok(r) | Err(r) => r,
    }
}

async fn supprimer_(state: &AppState, p: &Personne, id: &str) -> Result<Response, Response> {
    let id = acces::id_chemin(id)?;
    let mut tx = acces::transaction(state.pool()).await.map_err(bd)?;
    let n = acces::note(&mut tx, p, id)
        .await
        .map_err(bd)?
        .ok_or_else(introuvable)?;
    if n.rang < ECRITURE {
        return Err(acces::interdit_ecriture());
    }
    sqlx::query(
        "UPDATE notes SET supprime_le = now(), revision = nextval('revisions')
         WHERE id = $1 AND supprime_le IS NULL",
    )
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(bd)?;
    tx.commit().await.map_err(bd)?;
    Ok(sans_contenu())
}

pub async fn restaurer(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
) -> Response {
    match restaurer_(&state, &p, &id).await {
        Ok(r) | Err(r) => r,
    }
}

async fn restaurer_(state: &AppState, p: &Personne, id: &str) -> Result<Response, Response> {
    let id = acces::id_chemin(id)?;
    let mut tx = acces::transaction(state.pool()).await.map_err(bd)?;
    let n = acces::note(&mut tx, p, id)
        .await
        .map_err(bd)?
        .ok_or_else(introuvable)?;
    if n.rang < PROPRIETAIRE {
        return Err(acces::reserve_au_proprietaire());
    }
    if n.deleted_at.is_none() {
        return Ok(ok(&n));
    }
    sqlx::query(
        "UPDATE notes SET supprime_le = NULL, revision = nextval('revisions'),
             dossier_id = CASE WHEN dossier_id IN (SELECT id FROM dossiers WHERE supprime_le IS NOT NULL)
                               THEN NULL ELSE dossier_id END
         WHERE id = $1",
    )
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(bd)?;
    let n = acces::note(&mut tx, p, id)
        .await
        .map_err(bd)?
        .ok_or_else(introuvable)?;
    tx.commit().await.map_err(bd)?;
    Ok(ok(&n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titre_de_copie_borne_et_nettoye() {
        let quand = chrono::DateTime::parse_from_rfc3339("2026-12-02T10:30:00Z")
            .unwrap()
            .with_timezone(&chrono::Utc);
        assert_eq!(
            titre_de_copie("Courses", Some(" Pixel\n7 "), quand),
            "Courses (conflit Pixel7, 2026-12-02 10:30)"
        );
        assert_eq!(
            titre_de_copie("Courses", Some("  "), quand),
            "Courses (conflit, 2026-12-02 10:30)"
        );
        let long = "é".repeat(acces::TITRE_MAX);
        assert_eq!(
            titre_de_copie(&long, None, quand).chars().count(),
            acces::TITRE_MAX
        );
    }
}
