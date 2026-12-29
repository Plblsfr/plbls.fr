use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::StatusCode,
    response::Response,
};
use chrono::{DateTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::{
    etat::AppState,
    garde::Personne,
    http::{bd, conflit, corps, erreur, facultatif, introuvable, invalide, ok, sans_contenu},
};

pub const COLONNES: &str = "m.id, m.proprietaire AS owner, m.sha256, m.nom AS name, m.mime AS type, \
     m.genre AS kind, m.taille AS size, m.largeur AS width, m.hauteur AS height, m.duree_ms AS duration_ms, \
     m.pris_le AS taken_at, m.latitude, m.longitude, m.lieu AS place, m.appareil_photo AS camera, \
     m.source_appareil AS device, m.source_id, m.favori AS favorite, m.archive AS archived, m.rotation, (m.retouche - 'strokes' - 'notes') AS edits, m.rendu AS rendered, \
     CASE m.etat WHEN 'pret' THEN 'ready' ELSE 'processing' END AS state, \
     m.taille_miniature IS NOT NULL AS thumbnail, m.taille_apercu IS NOT NULL AS preview, \
     (m.taille_video IS NOT NULL OR m.video_directe) AS playable, \
     m.revision, m.cree_le AS created_at, m.supprime_le AS deleted_at";

const LIMITE_DEFAUT: i64 = 200;
const LIMITE_MAX: i64 = 1000;

#[derive(Serialize, sqlx::FromRow, Debug)]
pub struct Media {
    pub id: Uuid,
    pub owner: String,
    pub sha256: String,
    pub name: String,
    #[serde(rename = "type")]
    #[sqlx(rename = "type")]
    pub genre: String,
    pub kind: String,
    pub size: i64,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub duration_ms: Option<i64>,
    pub taken_at: DateTime<Utc>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub place: Option<String>,
    pub camera: Option<String>,
    pub device: Option<String>,
    pub source_id: Option<String>,
    pub favorite: bool,
    pub archived: bool,
    pub rotation: i16,
    pub edits: Option<serde_json::Value>,
    pub rendered: Option<Uuid>,
    pub state: String,
    pub thumbnail: bool,
    pub preview: bool,
    pub playable: bool,
    pub revision: i64,
    pub created_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

pub fn email(p: &Personne) -> String {
    p.identite.email.trim().to_lowercase()
}

pub const VISIBLE: &str = "(m.proprietaire = $2 OR (m.supprime_le IS NULL AND EXISTS ( \
     SELECT 1 FROM album_medias am JOIN albums a ON a.id = am.album_id \
     WHERE am.media_id = m.id AND (a.proprietaire = $2 OR EXISTS ( \
     SELECT 1 FROM album_partages s WHERE s.album_id = a.id \
     AND (s.compte = $2 OR (s.compte IS NULL AND s.email = $3)))))))";

pub fn id_chemin(texte: &str) -> Result<Uuid, Response> {
    Uuid::parse_str(texte).map_err(|_| introuvable())
}

pub async fn visible(state: &AppState, p: &Personne, id: Uuid) -> Result<Media, Response> {
    sqlx::query_as::<_, Media>(sqlx::AssertSqlSafe(format!(
        "SELECT {COLONNES} FROM medias m WHERE m.id = $1 AND {VISIBLE}"
    )))
    .bind(id)
    .bind(p.sub())
    .bind(email(p))
    .fetch_optional(state.pool())
    .await
    .map_err(bd)?
    .ok_or_else(introuvable)
}

pub async fn a_moi(state: &AppState, p: &Personne, id: &str) -> Result<Media, Response> {
    let id = id_chemin(id)?;
    let m = visible(state, p, id).await?;
    if m.owner != p.sub() {
        return Err(erreur(
            StatusCode::FORBIDDEN,
            "forbidden",
            "seul le propriétaire modifie ce média",
        ));
    }
    Ok(m)
}

#[derive(Deserialize)]
pub struct Liste {
    #[serde(default)]
    filter: Option<String>,
    #[serde(default)]
    cursor: Option<String>,
    #[serde(default)]
    limit: Option<i64>,
    #[serde(default)]
    from: Option<DateTime<Utc>>,
    #[serde(default)]
    to: Option<DateTime<Utc>>,
    #[serde(default)]
    q: Option<String>,
    #[serde(default)]
    person: Option<String>,
    #[serde(default)]
    faces: Option<String>,
    #[serde(default)]
    zone: Option<String>,
}

fn zone_de(texte: Option<&str>) -> Option<Option<Vec<f64>>> {
    let Some(texte) = texte.filter(|t| !t.is_empty()) else {
        return Some(None);
    };
    let bornes: Vec<f64> = texte
        .split(',')
        .map(|x| x.parse().ok().filter(|v: &f64| v.is_finite()))
        .collect::<Option<_>>()?;
    (bornes.len() == 4).then_some(Some(bornes))
}

pub fn personnes_de(texte: Option<&str>) -> Option<Vec<Uuid>> {
    let ids: Vec<Uuid> = texte
        .unwrap_or("")
        .split(',')
        .filter(|x| !x.is_empty())
        .map(Uuid::parse_str)
        .collect::<Result<_, _>>()
        .ok()?;
    (ids.len() <= 10).then_some(ids)
}

fn curseur(texte: &str) -> Option<(DateTime<Utc>, Uuid)> {
    let (ms, id) = texte.split_once('_')?;
    Some((
        Utc.timestamp_millis_opt(ms.parse().ok()?).single()?,
        Uuid::parse_str(id).ok()?,
    ))
}

pub fn curseur_de(m: &Media) -> String {
    format!("{}_{}", m.taken_at.timestamp_millis(), m.id)
}

pub async fn lister(
    State(state): State<AppState>,
    p: Personne,
    Query(q): Query<Liste>,
) -> Response {
    let filtre = q.filter.as_deref().unwrap_or("all");
    if !matches!(filtre, "all" | "favorites" | "archive" | "trash") {
        return invalide("filter : all, favorites, archive ou trash");
    }
    let apres = match q.cursor.as_deref().map(curseur) {
        Some(None) => return invalide("cursor illisible"),
        Some(Some(c)) => Some(c),
        None => None,
    };
    let limite = q.limit.unwrap_or(LIMITE_DEFAUT).clamp(1, LIMITE_MAX);
    let Some(personnes) = personnes_de(q.person.as_deref()) else {
        return invalide("person : 10 identifiants au plus, séparés par des virgules");
    };
    if !matches!(q.faces.as_deref(), None | Some("solo" | "group")) {
        return invalide("faces : solo ou group");
    }
    let Some(zone) = zone_de(q.zone.as_deref()) else {
        return invalide(
            "zone : latitude et longitude minimales puis maximales, séparées par des virgules",
        );
    };
    let requete = crate::recherche::analyser(q.q.as_deref().unwrap_or(""));
    let lignes = sqlx::query_as::<_, Media>(sqlx::AssertSqlSafe(format!(
        "SELECT {COLONNES} FROM medias m
         WHERE m.proprietaire = $1
           AND CASE $2 WHEN 'trash' THEN m.supprime_le IS NOT NULL
               ELSE m.supprime_le IS NULL AND CASE $2 WHEN 'favorites' THEN m.favori
                    WHEN 'archive' THEN m.archive ELSE NOT m.archive END END
           AND ($3::timestamptz IS NULL OR (m.pris_le, m.id) < ($3, $4))
           AND ($5::timestamptz IS NULL OR m.pris_le >= $5)
           AND ($6::timestamptz IS NULL OR m.pris_le < $6)
           AND ($14::float8[] IS NULL OR (m.latitude BETWEEN $14[1] AND $14[3] AND m.longitude BETWEEN $14[2] AND $14[4])){}
         ORDER BY m.pris_le DESC, m.id DESC
         LIMIT $7",
        crate::recherche::FILTRE_RECHERCHE
    )))
    .bind(p.sub())
    .bind(filtre)
    .bind(apres.map(|a| a.0))
    .bind(apres.map(|a| a.1))
    .bind(q.from)
    .bind(q.to)
    .bind(limite + 1)
    .bind(&requete.annees)
    .bind(&requete.mois)
    .bind(&requete.mots)
    .bind(&personnes)
    .bind(q.faces.as_deref())
    .bind(&requete.jours)
    .bind(zone)
    .bind(&state.config().fuseau)
    .fetch_all(state.pool())
    .await;
    let mut lignes = match lignes {
        Ok(l) => l,
        Err(e) => return bd(e),
    };
    let suite = if lignes.len() as i64 > limite {
        lignes.truncate(limite as usize);
        lignes.last().map(curseur_de)
    } else {
        None
    };
    ok(&json!({ "media": lignes, "next": suite }))
}

pub async fn lire(State(state): State<AppState>, p: Personne, Path(id): Path<String>) -> Response {
    let id = match id_chemin(&id) {
        Ok(i) => i,
        Err(r) => return r,
    };
    match visible(&state, &p, id).await {
        Ok(m) => ok(&m),
        Err(r) => r,
    }
}

#[derive(Deserialize)]
struct Modification {
    #[serde(default, deserialize_with = "facultatif")]
    favorite: Option<Option<bool>>,
    #[serde(default, deserialize_with = "facultatif")]
    archived: Option<Option<bool>>,
    #[serde(default, deserialize_with = "facultatif")]
    rotation: Option<Option<i16>>,
    #[serde(default, deserialize_with = "facultatif")]
    taken_at: Option<Option<DateTime<Utc>>>,
    #[serde(default, deserialize_with = "facultatif")]
    edits: Option<Option<Retouche>>,
}

const FILTRES: [&str; 6] = ["bw", "sepia", "vivid", "fade", "vintage", "warm"];

#[derive(Serialize, Deserialize, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Retouche {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    crop: Option<[f64; 4]>,
    #[serde(default)]
    brightness: i16,
    #[serde(default)]
    contrast: i16,
    #[serde(default)]
    saturation: i16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    filter: Option<String>,
}

impl Retouche {
    fn normaliser(mut self) -> Result<Option<serde_json::Value>, &'static str> {
        if [self.brightness, self.contrast, self.saturation]
            .iter()
            .any(|v| !(-100..=100).contains(v))
        {
            return Err("brightness, contrast, saturation : de -100 à 100");
        }
        if self
            .filter
            .as_deref()
            .is_some_and(|f| !FILTRES.contains(&f))
        {
            return Err("filter : bw, sepia, vivid, fade, vintage ou warm");
        }
        if let Some([x, y, l, h]) = self.crop {
            let bon = [x, y, l, h].iter().all(|v| v.is_finite())
                && x >= 0.0
                && y >= 0.0
                && l >= 0.01
                && h >= 0.01
                && x + l <= 1.0 + 1e-6
                && y + h <= 1.0 + 1e-6;
            if !bon {
                return Err("crop : [x, y, largeur, hauteur] en fractions de l'image");
            }
            if [x, y, l, h] == [0.0, 0.0, 1.0, 1.0] {
                self.crop = None;
            }
        }
        Ok((self != Retouche::default()).then(|| json!(self)))
    }
}

pub async fn modifier(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    octets: Bytes,
) -> Response {
    let m: Modification = match corps(&octets, "corps JSON attendu") {
        Ok(m) => m,
        Err(r) => return r,
    };
    let nul = [
        m.favorite.is_some_and(|v| v.is_none()),
        m.archived.is_some_and(|v| v.is_none()),
        m.rotation.is_some_and(|v| v.is_none()),
        m.taken_at.is_some_and(|v| v.is_none()),
    ];
    if nul.iter().any(|n| *n) {
        return invalide("valeur nulle refusée");
    }
    let rotation = m.rotation.flatten();
    if rotation.is_some_and(|r| ![0, 90, 180, 270].contains(&r)) {
        return invalide("rotation : 0, 90, 180 ou 270");
    }
    let retouche = match m.edits.map(|r| r.map_or(Ok(None), Retouche::normaliser)) {
        Some(Err(e)) => return invalide(e),
        Some(Ok(r)) => Some(r),
        None => None,
    };
    let media = match a_moi(&state, &p, &id).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let annule = retouche.is_some();
    if media.rendered.is_some() && matches!(retouche, Some(Some(_))) {
        return conflit("photo retouchée avec une version plus récente de l'application");
    }
    let r = sqlx::query(
        "UPDATE medias SET favori = COALESCE($2, favori), archive = COALESCE($3, archive),
             rotation = COALESCE($4, rotation), pris_le = COALESCE($5, pris_le),
             date_fiable = date_fiable OR $5::timestamptz IS NOT NULL,
             retouche = CASE WHEN $6 THEN $7 ELSE retouche END,
             rendu = CASE WHEN $6 THEN NULL ELSE rendu END,
             revision = nextval('revision')
         WHERE id = $1",
    )
    .bind(media.id)
    .bind(m.favorite.flatten())
    .bind(m.archived.flatten())
    .bind(rotation)
    .bind(m.taken_at.flatten())
    .bind(annule)
    .bind(retouche.flatten().map(sqlx::types::Json))
    .execute(state.pool())
    .await;
    if let Err(e) = r {
        return bd(e);
    }
    if let Some(version) = media.rendered.filter(|_| annule) {
        crate::retouche::effacer_rendu(&state, media.id, version).await;
    }
    match visible(&state, &p, media.id).await {
        Ok(m) => ok(&m),
        Err(r) => r,
    }
}

pub async fn effacer_definitivement(state: &AppState, ids: &[Uuid]) -> Result<usize, sqlx::Error> {
    let mut n = 0;
    for id in ids {
        if let Err(e) = crate::objets::effacer(state, *id).await {
            tracing::warn!("média {id} : objets non effacés ({e})");
            continue;
        }
        let _ = tokio::fs::remove_file(state.config().envois.join(id.to_string())).await;
        n += sqlx::query("DELETE FROM medias WHERE id = $1")
            .bind(id)
            .execute(state.pool())
            .await?
            .rows_affected() as usize;
    }
    Ok(n)
}

pub async fn supprimer(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
) -> Response {
    let m = match a_moi(&state, &p, &id).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    if m.deleted_at.is_some() {
        return match effacer_definitivement(&state, &[m.id]).await {
            Ok(1) => sans_contenu(),
            Ok(_) => crate::http::interne(),
            Err(e) => bd(e),
        };
    }
    match sqlx::query(
        "UPDATE medias SET supprime_le = now(), revision = nextval('revision') WHERE id = $1",
    )
    .bind(m.id)
    .execute(state.pool())
    .await
    {
        Ok(_) => sans_contenu(),
        Err(e) => bd(e),
    }
}

pub async fn restaurer(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
) -> Response {
    let m = match a_moi(&state, &p, &id).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    if let Err(e) = sqlx::query(
        "UPDATE medias SET supprime_le = NULL, revision = nextval('revision')
         WHERE id = $1 AND supprime_le IS NOT NULL",
    )
    .bind(m.id)
    .execute(state.pool())
    .await
    {
        return bd(e);
    }
    match visible(&state, &p, m.id).await {
        Ok(m) => ok(&m),
        Err(r) => r,
    }
}
