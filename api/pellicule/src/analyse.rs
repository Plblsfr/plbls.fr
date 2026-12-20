use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    response::Response,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::{
    etat::AppState,
    garde::Personne,
    http::{bd, corps, introuvable, invalide, ok, sans_contenu},
    medias::id_chemin,
    recherche::sans_accents,
};

pub const SEUIL_VISAGE: f32 = 0.42;
const ETIQUETTES_MAX: usize = 40;
const VISAGES_MAX: usize = 40;

#[derive(Deserialize)]
pub struct Attente {
    #[serde(default)]
    limit: Option<i64>,
}

#[derive(Serialize, sqlx::FromRow)]
struct AAnalyser {
    id: Uuid,
    kind: String,
    preview: bool,
    thumbnail: bool,
}

pub async fn en_attente(
    State(state): State<AppState>,
    p: Personne,
    Query(q): Query<Attente>,
) -> Response {
    let lignes = sqlx::query_as::<_, AAnalyser>(
        "SELECT id, genre AS kind, taille_apercu IS NOT NULL AS preview, taille_miniature IS NOT NULL AS thumbnail
         FROM medias
         WHERE proprietaire = $1 AND etat = 'pret' AND analyse_le IS NULL AND supprime_le IS NULL
         ORDER BY pris_le DESC LIMIT $2",
    )
    .bind(p.sub())
    .bind(q.limit.unwrap_or(50).clamp(1, 500))
    .fetch_all(state.pool())
    .await;
    let restants: Result<i64, _> = sqlx::query_scalar(
        "SELECT count(*) FROM medias
         WHERE proprietaire = $1 AND etat = 'pret' AND analyse_le IS NULL AND supprime_le IS NULL",
    )
    .bind(p.sub())
    .fetch_one(state.pool())
    .await;
    match (lignes, restants) {
        (Ok(l), Ok(n)) => ok(&json!({ "media": l, "remaining": n })),
        (Err(e), _) | (_, Err(e)) => bd(e),
    }
}

#[derive(Deserialize)]
struct Etiquette {
    label: String,
    score: f32,
}

#[derive(Deserialize)]
struct Visage {
    #[serde(rename = "box")]
    cadre: [f32; 4],
    embedding: Vec<f32>,
}

#[derive(Deserialize)]
struct Analyse {
    #[serde(default)]
    labels: Vec<Etiquette>,
    #[serde(default)]
    faces: Vec<Visage>,
}

pub fn cosinus(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return -1.0;
    }
    let (mut p, mut na, mut nb) = (0f32, 0f32, 0f32);
    for (x, y) in a.iter().zip(b) {
        p += x * y;
        na += x * x;
        nb += y * y;
    }
    if na == 0.0 || nb == 0.0 {
        return -1.0;
    }
    p / (na.sqrt() * nb.sqrt())
}

pub fn plus_proche<'a>(
    empreinte: &[f32],
    connus: impl IntoIterator<Item = (Uuid, &'a [f32])>,
) -> Option<Uuid> {
    connus
        .into_iter()
        .map(|(p, e)| (p, cosinus(empreinte, e)))
        .filter(|(_, s)| *s >= SEUIL_VISAGE)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(p, _)| p)
}

fn valider(a: &Analyse) -> Result<(), &'static str> {
    if a.labels.len() > ETIQUETTES_MAX || a.faces.len() > VISAGES_MAX {
        return Err("trop d'étiquettes ou de visages");
    }
    if a.labels
        .iter()
        .any(|l| l.label.trim().is_empty() || l.label.chars().count() > 60 || !l.score.is_finite())
    {
        return Err("étiquette invalide");
    }
    if a.faces.iter().any(|f| {
        !(16..=1024).contains(&f.embedding.len())
            || f.embedding.iter().any(|v| !v.is_finite())
            || f.cadre
                .iter()
                .any(|v| !v.is_finite() || !(-0.1..=1.1).contains(v))
    }) {
        return Err("visage invalide");
    }
    Ok(())
}

pub async fn deposer(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    octets: Bytes,
) -> Response {
    let id = match id_chemin(&id) {
        Ok(i) => i,
        Err(r) => return r,
    };
    let a: Analyse = match corps(&octets, "labels [{label, score}], faces [{box, embedding}]") {
        Ok(a) => a,
        Err(r) => return r,
    };
    if let Err(m) = valider(&a) {
        return invalide(m);
    }
    match enregistrer(&state, p.sub(), id, a).await {
        Ok(true) => sans_contenu(),
        Ok(false) => introuvable(),
        Err(e) => bd(e),
    }
}

async fn enregistrer(
    state: &AppState,
    proprietaire: &str,
    id: Uuid,
    a: Analyse,
) -> Result<bool, sqlx::Error> {
    let mut tx = state.pool().begin().await?;
    let present: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM medias WHERE id = $1 AND proprietaire = $2 FOR UPDATE")
            .bind(id)
            .bind(proprietaire)
            .fetch_optional(&mut *tx)
            .await?;
    if present.is_none() {
        return Ok(false);
    }
    sqlx::query("DELETE FROM etiquettes WHERE media_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM visages WHERE media_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    for l in &a.labels {
        let nom = l.label.trim().to_lowercase();
        sqlx::query(
            "INSERT INTO etiquettes (media_id, etiquette, cle, score) VALUES ($1, $2, $3, $4)
             ON CONFLICT (media_id, etiquette) DO UPDATE SET score = GREATEST(etiquettes.score, EXCLUDED.score)",
        )
        .bind(id)
        .bind(&nom)
        .bind(sans_accents(&nom))
        .bind(l.score)
        .execute(&mut *tx)
        .await?;
    }
    if !a.faces.is_empty() {
        let connus: Vec<(Uuid, Vec<f32>)> = sqlx::query_as(
            "SELECT personne_id, empreinte FROM visages
             WHERE proprietaire = $1 AND personne_id IS NOT NULL",
        )
        .bind(proprietaire)
        .fetch_all(&mut *tx)
        .await?;
        for f in &a.faces {
            let personne =
                match plus_proche(&f.embedding, connus.iter().map(|(p, e)| (*p, e.as_slice()))) {
                    Some(p) => p,
                    None => {
                        let p = Uuid::new_v4();
                        sqlx::query("INSERT INTO personnes (id, proprietaire) VALUES ($1, $2)")
                            .bind(p)
                            .bind(proprietaire)
                            .execute(&mut *tx)
                            .await?;
                        p
                    }
                };
            let [x, y, l, h] = f.cadre;
            sqlx::query(
                "INSERT INTO visages (id, media_id, proprietaire, personne_id, x, y, largeur, hauteur, empreinte)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
            )
            .bind(Uuid::new_v4())
            .bind(id)
            .bind(proprietaire)
            .bind(personne)
            .bind(x)
            .bind(y)
            .bind(l)
            .bind(h)
            .bind(&f.embedding)
            .execute(&mut *tx)
            .await?;
        }
    }
    sqlx::query("UPDATE medias SET analyse_le = now() WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(true)
}

type VisageVu = (Option<Uuid>, Option<String>, f32, f32, f32, f32);

#[derive(sqlx::FromRow)]
struct PersonneLigne {
    id: Uuid,
    name: Option<String>,
    count: i64,
    cover_id: Option<Uuid>,
    x: Option<f32>,
    y: Option<f32>,
    l: Option<f32>,
    h: Option<f32>,
}

#[derive(Deserialize)]
pub struct FiltrePersonnes {
    #[serde(default)]
    hidden: bool,
}

pub async fn personnes(
    State(state): State<AppState>,
    p: Personne,
    Query(f): Query<FiltrePersonnes>,
) -> Response {
    let lignes = sqlx::query_as::<_, PersonneLigne>(
        "SELECT pe.id, pe.nom AS name, count(DISTINCT v.media_id) AS count,
                (array_agg(v.media_id ORDER BY m.pris_le DESC))[1] AS cover_id,
                (array_agg(v.x ORDER BY m.pris_le DESC))[1] AS x,
                (array_agg(v.y ORDER BY m.pris_le DESC))[1] AS y,
                (array_agg(v.largeur ORDER BY m.pris_le DESC))[1] AS l,
                (array_agg(v.hauteur ORDER BY m.pris_le DESC))[1] AS h
         FROM personnes pe
         JOIN visages v ON v.personne_id = pe.id
         JOIN medias m ON m.id = v.media_id AND m.supprime_le IS NULL
         WHERE pe.proprietaire = $1 AND pe.masque = $2
         GROUP BY pe.id
         HAVING pe.nom IS NOT NULL OR count(DISTINCT v.media_id) >= 2
         ORDER BY pe.nom IS NULL, count(DISTINCT v.media_id) DESC, pe.nom",
    )
    .bind(p.sub())
    .bind(f.hidden)
    .fetch_all(state.pool())
    .await;
    match lignes {
        Ok(l) => ok(&json!({ "people": l.into_iter().map(|p| json!({
            "id": p.id,
            "name": p.name,
            "hidden": f.hidden,
            "count": p.count,
            "cover_id": p.cover_id,
            "cover_box": [p.x, p.y, p.l, p.h],
        })).collect::<Vec<_>>() })),
        Err(e) => bd(e),
    }
}

#[derive(Deserialize)]
struct Renommage {
    #[serde(default, deserialize_with = "crate::http::facultatif")]
    name: Option<Option<String>>,
    #[serde(default)]
    hidden: Option<bool>,
}

pub async fn renommer(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    octets: Bytes,
) -> Response {
    let id = match id_chemin(&id) {
        Ok(i) => i,
        Err(r) => return r,
    };
    let r: Renommage = match corps(
        &octets,
        "corps attendu : {name, hidden}, champs facultatifs",
    ) {
        Ok(r) => r,
        Err(r) => return r,
    };
    let change_nom = r.name.is_some();
    let nom = r
        .name
        .flatten()
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty());
    if nom.as_ref().is_some_and(|n| n.chars().count() > 80) {
        return invalide("nom trop long");
    }
    let fait: Result<Option<(Option<String>, bool)>, _> = sqlx::query_as(
        "UPDATE personnes SET nom = CASE WHEN $5 THEN $3 ELSE nom END,
                              cle = CASE WHEN $5 THEN $4 ELSE cle END,
                              masque = coalesce($6, masque)
         WHERE id = $1 AND proprietaire = $2
         RETURNING nom, masque",
    )
    .bind(id)
    .bind(p.sub())
    .bind(&nom)
    .bind(nom.as_deref().map(sans_accents))
    .bind(change_nom)
    .bind(r.hidden)
    .fetch_optional(state.pool())
    .await;
    match fait {
        Ok(Some((nom, masque))) => ok(&json!({ "id": id, "name": nom, "hidden": masque })),
        Ok(None) => introuvable(),
        Err(e) => bd(e),
    }
}

#[derive(Deserialize)]
struct Fusion {
    into: Uuid,
}

pub async fn fusionner(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    octets: Bytes,
) -> Response {
    let id = match id_chemin(&id) {
        Ok(i) => i,
        Err(r) => return r,
    };
    let f: Fusion = match corps(&octets, "into") {
        Ok(f) => f,
        Err(r) => return r,
    };
    if f.into == id {
        return invalide("une personne ne fusionne pas avec elle-même");
    }
    let resultat = async {
        let mut tx = state.pool().begin().await?;
        let n: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM personnes WHERE proprietaire = $1 AND id = ANY($2)",
        )
        .bind(p.sub())
        .bind([id, f.into])
        .fetch_one(&mut *tx)
        .await?;
        if n != 2 {
            return Ok(false);
        }
        sqlx::query("UPDATE visages SET personne_id = $2 WHERE personne_id = $1")
            .bind(id)
            .bind(f.into)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "UPDATE personnes SET nom = COALESCE(personnes.nom, a.nom), cle = COALESCE(personnes.cle, a.cle)
             FROM personnes a WHERE personnes.id = $2 AND a.id = $1",
        )
        .bind(id)
        .bind(f.into)
        .execute(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM personnes WHERE id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok::<_, sqlx::Error>(true)
    }
    .await;
    match resultat {
        Ok(true) => sans_contenu(),
        Ok(false) => introuvable(),
        Err(e) => bd(e),
    }
}

pub async fn du_media(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
) -> Response {
    let id = match id_chemin(&id) {
        Ok(i) => i,
        Err(r) => return r,
    };
    if let Err(r) = crate::medias::visible(&state, &p, id).await {
        return r;
    }
    let etiquettes: Result<Vec<String>, _> = sqlx::query_scalar(
        "SELECT etiquette FROM etiquettes WHERE media_id = $1 ORDER BY score DESC",
    )
    .bind(id)
    .fetch_all(state.pool())
    .await;
    let visages: Result<Vec<VisageVu>, _> = sqlx::query_as(
        "SELECT v.personne_id, pe.nom, v.x, v.y, v.largeur, v.hauteur FROM visages v
         LEFT JOIN personnes pe ON pe.id = v.personne_id
         WHERE v.media_id = $1 AND v.proprietaire = $2",
    )
    .bind(id)
    .bind(p.sub())
    .fetch_all(state.pool())
    .await;
    match (etiquettes, visages) {
        (Ok(e), Ok(v)) => ok(&json!({
            "labels": e,
            "faces": v.into_iter().map(|(pid, nom, x, y, l, h)| json!({ "person_id": pid, "name": nom, "box": [x, y, l, h] })).collect::<Vec<_>>(),
        })),
        (Err(e), _) | (_, Err(e)) => bd(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cosinus_et_seuil() {
        assert!((cosinus(&[1.0, 0.0], &[1.0, 0.0]) - 1.0).abs() < 1e-6);
        assert_eq!(cosinus(&[1.0], &[1.0, 2.0]), -1.0);
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        let connus = [(a, &[1.0f32, 0.1][..]), (b, &[0.0f32, 1.0][..])];
        assert_eq!(plus_proche(&[0.9, 0.2], connus), Some(a));
        assert_eq!(plus_proche(&[-1.0, -1.0], connus), None);
    }
}
