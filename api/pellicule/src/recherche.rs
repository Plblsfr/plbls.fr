use axum::{extract::State, response::Response};
use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::json;
use uuid::Uuid;

use crate::{
    etat::AppState,
    garde::Personne,
    http::{bd, ok},
    medias::{COLONNES, Media},
};

pub const FUSEAU: &str = "Europe/Paris";

const MOIS: [&str; 12] = [
    "janvier",
    "fevrier",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "aout",
    "septembre",
    "octobre",
    "novembre",
    "decembre",
];

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Requete {
    pub annees: Vec<i32>,
    pub mois: Vec<i32>,
    pub jours: Vec<i32>,
    pub mots: Vec<String>,
}

pub fn sans_accents(texte: &str) -> String {
    texte
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' | 'õ' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            'ÿ' => 'y',
            'ñ' => 'n',
            'œ' => 'o',
            'æ' => 'a',
            c => c,
        })
        .collect()
}

pub fn analyser(texte: &str) -> Requete {
    let mut r = Requete::default();
    for mot in sans_accents(texte)
        .split(|c: char| c.is_whitespace() || c == ',')
        .map(|m| m.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|m| !m.is_empty())
        .take(8)
    {
        if mot.len() == 4
            && let Ok(a) = mot.parse::<i32>()
            && (1800..=2200).contains(&a)
        {
            r.annees.push(a);
        } else if let Some(i) = MOIS.iter().position(|m| *m == mot) {
            r.mois.push(i as i32 + 1);
        } else if !matches!(
            mot,
            "de" | "du" | "des" | "la" | "le" | "les" | "en" | "a" | "et"
        ) {
            r.mots.push(commun::sql::echapper_like(mot));
        }
    }
    if !r.mois.is_empty() {
        r.mots.retain(|m| {
            let jour = if m == "1er" {
                Some(1)
            } else {
                m.parse().ok().filter(|j| (1..=31).contains(j))
            };
            r.jours.extend(jour);
            jour.is_none()
        });
    }
    r
}

pub const FILTRE_RECHERCHE: &str = "
           AND (cardinality($8::int[]) = 0 OR extract(year FROM m.pris_le AT TIME ZONE 'Europe/Paris')::int = ANY($8))
           AND (cardinality($9::int[]) = 0 OR extract(month FROM m.pris_le AT TIME ZONE 'Europe/Paris')::int = ANY($9))
           AND (cardinality($13::int[]) = 0 OR extract(day FROM m.pris_le AT TIME ZONE 'Europe/Paris')::int = ANY($13))
           AND NOT EXISTS (SELECT 1 FROM unnest($10::text[]) AS t(mot) WHERE NOT (
                (cardinality($13::int[]) = 0 AND m.nom ILIKE '%' || t.mot || '%' ESCAPE '\\')
                OR (' ' || coalesce(m.lieu_cle, '')) LIKE '% ' || t.mot || '%' ESCAPE '\\'
                OR coalesce(m.appareil_photo, '') ILIKE '%' || t.mot || '%' ESCAPE '\\'
                OR EXISTS (SELECT 1 FROM etiquettes e WHERE e.media_id = m.id AND e.score >= 0.15
                           AND ((' ' || e.cle || ' ') LIKE '% ' || t.mot || ' %' ESCAPE '\\'
                                OR (' ' || e.cle || ' ') LIKE '% ' || regexp_replace(t.mot, '(?<=..)[sx]$', '') || ' %' ESCAPE '\\'))
                OR EXISTS (SELECT 1 FROM visages v JOIN personnes pe ON pe.id = v.personne_id
                           WHERE v.media_id = m.id AND pe.cle LIKE t.mot || '%' ESCAPE '\\')))
           AND NOT EXISTS (SELECT 1 FROM unnest($11::uuid[]) AS pe(id) WHERE NOT EXISTS (
                SELECT 1 FROM visages v WHERE v.media_id = m.id AND v.personne_id = pe.id))
           AND CASE $12::text
                WHEN 'solo' THEN (SELECT count(*) FROM visages v WHERE v.media_id = m.id) = 1
                WHEN 'group' THEN (SELECT count(*) FROM visages v WHERE v.media_id = m.id) >= 2
                ELSE true END";

#[derive(Serialize, sqlx::FromRow)]
struct Mois {
    month: String,
    count: i64,
}

pub async fn frise(State(state): State<AppState>, p: Personne) -> Response {
    let lignes = sqlx::query_as::<_, Mois>(
        "SELECT to_char(pris_le AT TIME ZONE 'Europe/Paris', 'YYYY-MM') AS month, count(*) AS count
         FROM medias WHERE proprietaire = $1 AND supprime_le IS NULL AND NOT archive
         GROUP BY 1 ORDER BY 1 DESC",
    )
    .bind(p.sub())
    .fetch_all(state.pool())
    .await;
    match lignes {
        Ok(l) => ok(&json!({ "months": l })),
        Err(e) => bd(e),
    }
}

#[derive(Serialize, sqlx::FromRow)]
struct Point {
    id: Uuid,
    latitude: f64,
    longitude: f64,
    taken_at: DateTime<Utc>,
    thumbnail: bool,
}

pub async fn lieux(State(state): State<AppState>, p: Personne) -> Response {
    let lignes = sqlx::query_as::<_, Point>(
        "SELECT id, latitude, longitude, pris_le AS taken_at, taille_miniature IS NOT NULL AS thumbnail
         FROM medias
         WHERE proprietaire = $1 AND latitude IS NOT NULL AND longitude IS NOT NULL
           AND supprime_le IS NULL AND NOT archive
         ORDER BY pris_le DESC LIMIT 50000",
    )
    .bind(p.sub())
    .fetch_all(state.pool())
    .await;
    match lignes {
        Ok(l) => ok(&json!({ "places": l })),
        Err(e) => bd(e),
    }
}

pub async fn souvenirs(State(state): State<AppState>, p: Personne) -> Response {
    let lignes = sqlx::query_as::<_, Media>(sqlx::AssertSqlSafe(format!(
        "SELECT {COLONNES} FROM medias m
         WHERE m.proprietaire = $1 AND m.supprime_le IS NULL AND NOT m.archive AND m.etat = 'pret'
           AND to_char(m.pris_le AT TIME ZONE '{FUSEAU}', 'MM-DD') = to_char(now() AT TIME ZONE '{FUSEAU}', 'MM-DD')
           AND extract(year FROM m.pris_le AT TIME ZONE '{FUSEAU}') < extract(year FROM now() AT TIME ZONE '{FUSEAU}')
         ORDER BY m.pris_le DESC, m.id DESC LIMIT 200"
    )))
    .bind(p.sub())
    .fetch_all(state.pool())
    .await;
    match lignes {
        Ok(l) => ok(&json!({ "media": l })),
        Err(e) => bd(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annees_mois_et_mots() {
        let r = analyser("Plage août 2024, chien de Léa");
        assert_eq!(r.annees, [2024]);
        assert_eq!(r.mois, [8]);
        assert_eq!(r.mots, ["plage", "chien", "lea"]);
        assert!(r.jours.is_empty());
    }

    #[test]
    fn un_jour_et_un_mois_font_une_date() {
        let r = analyser("15 août");
        assert_eq!((r.jours, r.mois), (vec![15], vec![8]));
        assert!(r.mots.is_empty());
        assert_eq!(analyser("plage 1er mai").jours, [1]);
        assert_eq!(analyser("15").mots, ["15"]);
    }

    #[test]
    fn caracteres_de_like_echappes_et_mots_limites() {
        let r = analyser("50%50 x_y a b c d e f g h i j");
        assert_eq!(r.mots[..2], ["50\\%50", "x\\_y"]);
        assert_eq!(r.mots.len(), 7);
    }

    #[test]
    fn vide() {
        assert_eq!(analyser("  , "), Requete::default());
    }
}
