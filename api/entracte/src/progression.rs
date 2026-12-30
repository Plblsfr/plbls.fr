use std::{collections::HashMap, time::Instant};

use axum::{
    body::Body,
    extract::{Path, Query, State},
    response::Response,
};
use commun::evenements::{Donnees, Evenement};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::{
    badges,
    bibliotheque::{COLONNES, jointures, public, uuid},
    etat::AppState,
    garde::Personne,
    http::{self, bd, introuvable, invalide, objet, ok},
    sablier::{self, Lectures},
};

pub const SEUIL_VU: f64 = 0.9;
pub const DUREE_MAX: f64 = 86_400.0;
const REPRISE_MAX: i64 = 30;
const RETRAITS_MAX: usize = 1000;

pub fn valider(position: Option<f64>, duree: Option<f64>) -> Result<(f64, f64), &'static str> {
    let (Some(p), Some(d)) = (position, duree) else {
        return Err("position et durée requises");
    };
    if !(p.is_finite() && d.is_finite())
        || d <= 0.0
        || d > DUREE_MAX
        || p < 0.0
        || p > d * 1.05 + 5.0
    {
        return Err("position ou durée invalide");
    }
    Ok((p.min(d), d))
}

pub fn seuil_fin(duree: f64, generique: Option<f64>) -> f64 {
    let seuil = duree * SEUIL_VU;
    generique
        .filter(|g| g.is_finite() && *g > duree / 2.0)
        .map_or(seuil, |g| seuil.min(g))
}

pub async fn enregistrer(
    pool: &PgPool,
    sub: &str,
    titre: Uuid,
    position: f64,
    duree: f64,
    regarde: f64,
) -> Result<Vec<Uuid>, sqlx::Error> {
    let generique: Option<f64> =
        sqlx::query_scalar("SELECT debut FROM generiques WHERE titre_id = $1")
            .bind(titre)
            .fetch_optional(pool)
            .await?;
    let termine = position >= seuil_fin(duree, generique);
    sqlx::query(
        "INSERT INTO progression (sub, titre_id, position, duree, termine, secondes_vues)
         VALUES ($1, $2, $3, $4, $5, LEAST($4, $6))
         ON CONFLICT (sub, titre_id) DO UPDATE SET position = EXCLUDED.position, duree = EXCLUDED.duree,
           termine = EXCLUDED.termine, secondes_vues = LEAST(EXCLUDED.duree, progression.secondes_vues + $6),
           maj = now()",
    )
    .bind(sub)
    .bind(titre)
    .bind(position)
    .bind(duree)
    .bind(termine)
    .bind(regarde)
    .execute(pool)
    .await?;
    if !termine {
        return Ok(Vec::new());
    }
    sqlx::query(
        "INSERT INTO progression (sub, titre_id, position, duree, termine)
         SELECT $1, jumeau, $3, $4, true FROM titres_jumeaux WHERE titre_id = $2
         ON CONFLICT (sub, titre_id) DO UPDATE SET position = EXCLUDED.position, duree = EXCLUDED.duree,
           termine = true, maj = now()",
    )
    .bind(sub)
    .bind(titre)
    .bind(position)
    .bind(duree)
    .execute(pool)
    .await?;
    let vus: Vec<(Uuid, bool)> = sqlx::query_as(
        "WITH cibles AS (SELECT $2::uuid AS id UNION SELECT jumeau FROM titres_jumeaux WHERE titre_id = $2),
         efface AS (DELETE FROM marques WHERE sub = $1 AND titre_id IN (SELECT id FROM cibles))
         INSERT INTO vus (sub, titre_id) SELECT $1, id FROM cibles
         ON CONFLICT (sub, titre_id) DO UPDATE SET vu_le = now(), historique = true
         RETURNING titre_id, xmax = 0",
    )
    .bind(sub)
    .bind(titre)
    .fetch_all(pool)
    .await?;
    Ok(vus
        .into_iter()
        .filter_map(|(id, nouveau)| nouveau.then_some(id))
        .collect())
}

#[allow(clippy::too_many_arguments)]
pub async fn rapporter(
    pool: &PgPool,
    lectures: &Lectures,
    sub: &str,
    id: Uuid,
    position: f64,
    duree: f64,
    maintenant: Instant,
    saute: f64,
) -> Result<Option<Vec<Evenement>>, sqlx::Error> {
    let Some(titre) = sablier::titre(pool, id).await? else {
        return Ok(None);
    };
    let secondes = lectures.crediter(sub, id, position, maintenant);
    let vus = enregistrer(
        pool,
        sub,
        id,
        position,
        duree,
        f64::from(secondes).max(saute),
    )
    .await?;
    let mut evenements = Vec::new();
    if secondes > 0 {
        evenements.push(Evenement::nouveau(sub, titre.lecture(secondes)));
    }
    for vu in &vus {
        if let Some(t) = sablier::titre(pool, *vu).await? {
            evenements.push(Evenement::nouveau(sub, t.vu()));
        }
    }
    if !vus.is_empty()
        && let Some(serie) = titre.serie
        && sablier::serie_terminee(pool, sub, serie).await?
    {
        evenements.push(Evenement::nouveau(
            sub,
            Donnees::EntracteSerieTerminee {
                serie: serie.to_string(),
            },
        ));
    }
    evenements.extend(
        badges::regarder(pool, sub, id)
            .await?
            .iter()
            .map(|b| b.evenement(false)),
    );
    Ok(Some(evenements))
}

pub async fn progression(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    corps: Body,
) -> Result<Response, Response> {
    let id = uuid(&id)?;
    let corps = objet(corps).await?;
    let (position, duree) = valider(
        corps.get("position").and_then(Value::as_f64),
        corps.get("duration").and_then(Value::as_f64),
    )
    .map_err(invalide)?;
    state.flux().signaler(p.sub(), id, Instant::now());
    rapporter(
        state.pool(),
        state.lectures(),
        p.sub(),
        id,
        position,
        duree,
        Instant::now(),
        0.0,
    )
    .await
    .map_err(bd)?
    .ok_or_else(introuvable)?
    .into_iter()
    .for_each(|e| state.emetteur().emettre(e));
    Ok(http::sans_contenu())
}

pub async fn reprise(State(state): State<AppState>, p: Personne) -> Result<Response, Response> {
    let lignes = sqlx::query(sqlx::AssertSqlSafe(format!(
        "WITH vues AS (
            SELECT titre_id, coalesce(m.marque_le, v.vu_le) AS le
            FROM vus v FULL JOIN marques m USING (sub, titre_id)
            WHERE sub = $1 AND coalesce(m.vu, true)
         ),
         retirees AS (SELECT titre_id, retire_le FROM reprises_retirees WHERE sub = $1),
         commences AS (
            SELECT DISTINCT ON (coalesce(x.serie_id, x.id)) pr.titre_id AS id, pr.maj FROM progression pr JOIN titres x ON x.id = pr.titre_id
            WHERE pr.sub = $1 AND NOT pr.termine AND pr.position > 0 AND x.present
              AND NOT EXISTS (SELECT 1 FROM retirees r WHERE r.titre_id = coalesce(x.serie_id, x.id) AND r.retire_le >= pr.maj)
              AND NOT EXISTS (SELECT 1 FROM vues w JOIN titres a ON a.id = w.titre_id
                WHERE a.serie_id = x.serie_id AND (a.saison, a.episode) > (x.saison, x.episode) AND w.le > pr.maj)
            ORDER BY coalesce(x.serie_id, x.id), pr.maj DESC
         ),
         dernier AS (
            SELECT DISTINCT ON (e.serie_id) e.serie_id, e.saison, e.episode, v.le
            FROM vues v JOIN titres e ON e.id = v.titre_id
            WHERE e.genre = 'episode'
            ORDER BY e.serie_id, v.le DESC, e.saison DESC, e.episode DESC
         ),
         suivants AS (
            SELECT DISTINCT ON (d.serie_id) n.id, d.le AS maj
            FROM dernier d JOIN titres n ON n.serie_id = d.serie_id AND n.present
              AND (n.saison, n.episode) > (d.saison, d.episode)
            WHERE NOT EXISTS (SELECT 1 FROM vues w WHERE w.titre_id = n.id)
              AND NOT EXISTS (SELECT 1 FROM commences c JOIN titres ce ON ce.id = c.id WHERE ce.serie_id = d.serie_id)
              AND NOT EXISTS (SELECT 1 FROM retirees r WHERE r.titre_id = d.serie_id AND r.retire_le >= d.le)
            ORDER BY d.serie_id, n.saison, n.episode
         ),
         tous AS (SELECT id, maj FROM commences UNION ALL SELECT id, maj FROM suivants)
         SELECT {COLONNES}, tous.maj AS ordre {} JOIN tous ON tous.id = t.id ORDER BY tous.maj DESC LIMIT {REPRISE_MAX}",
        jointures("$1")
    )))
    .bind(p.sub())
    .fetch_all(state.pool())
    .await
    .map_err(bd)?;
    Ok(ok(
        &json!({ "items": lignes.iter().map(public).collect::<Vec<_>>() }),
    ))
}

pub async fn historique(
    State(state): State<AppState>,
    p: Personne,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Response> {
    let lire = |nom: &str, defaut: i64, max: i64| -> Result<i64, Response> {
        match q.get(nom).filter(|v| !v.is_empty()) {
            None => Ok(defaut),
            Some(v) => v
                .parse::<i64>()
                .ok()
                .filter(|n| (0..=max).contains(n))
                .ok_or_else(|| invalide("pagination invalide")),
        }
    };
    let debut = lire("start", 0, 1_000_000)?;
    let limite = lire("limit", 40, 100)?.max(1);
    let lignes = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {COLONNES}, count(*) OVER () AS total {} JOIN vus h ON h.titre_id = t.id AND h.sub = $1
         WHERE h.historique AND m.vu IS NOT FALSE
         ORDER BY h.vu_le DESC, t.saison DESC, t.episode DESC, t.id OFFSET $2 LIMIT $3",
        jointures("$1")
    )))
    .bind(p.sub())
    .bind(debut)
    .bind(limite)
    .fetch_all(state.pool())
    .await
    .map_err(bd)?;
    let total: i64 = match lignes.first() {
        Some(l) => l.get("total"),
        None => sqlx::query_scalar(
            "SELECT count(*) FROM vus v LEFT JOIN marques m USING (sub, titre_id)
             WHERE v.sub = $1 AND v.historique AND m.vu IS NOT FALSE",
        )
        .bind(p.sub())
        .fetch_one(state.pool())
        .await
        .map_err(bd)?,
    };
    Ok(ok(
        &json!({ "items": lignes.iter().map(public).collect::<Vec<_>>(), "total": total }),
    ))
}

async fn marquer(
    state: &AppState,
    sub: &str,
    titre: &str,
    saison: Option<i32>,
    corps: Body,
) -> Result<Response, Response> {
    let titre = uuid(titre)?;
    let vu = objet(corps)
        .await?
        .get("seen")
        .and_then(Value::as_bool)
        .ok_or_else(|| invalide("seen requis (vrai ou faux)"))?;
    let cibles: i64 = sqlx::query_scalar(
        "WITH cibles AS (
            SELECT id FROM titres WHERE genre <> 'serie' AND (id = $2 OR serie_id = $2)
              AND ($3::integer IS NULL OR (serie_id = $2 AND saison = $3))
         ),
         marquees AS (
            INSERT INTO marques (sub, titre_id, vu)
            SELECT $1, c.id, $4 FROM cibles c
              LEFT JOIN vus v ON v.sub = $1 AND v.titre_id = c.id
              LEFT JOIN marques m ON m.sub = $1 AND m.titre_id = c.id
            WHERE coalesce(m.vu, v.titre_id IS NOT NULL) <> $4
            ON CONFLICT (sub, titre_id) DO UPDATE SET vu = EXCLUDED.vu, marque_le = now()
         ),
         positions AS (
            UPDATE progression p SET termine = $4, position = CASE WHEN $4 THEN p.position ELSE 0 END
            FROM cibles c WHERE p.sub = $1 AND p.titre_id = c.id
         )
         SELECT count(*) FROM cibles",
    )
    .bind(sub)
    .bind(titre)
    .bind(saison)
    .bind(vu)
    .fetch_one(state.pool())
    .await
    .map_err(bd)?;
    if cibles == 0 {
        return Err(introuvable());
    }
    Ok(http::sans_contenu())
}

pub async fn marquer_titre(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
    corps: Body,
) -> Result<Response, Response> {
    marquer(&state, p.sub(), &id, None, corps).await
}

pub async fn marquer_saison(
    State(state): State<AppState>,
    p: Personne,
    Path((id, numero)): Path<(String, i32)>,
    corps: Body,
) -> Result<Response, Response> {
    marquer(&state, p.sub(), &id, Some(numero), corps).await
}

pub async fn retirer_reprise(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
) -> Result<Response, Response> {
    let retirees = sqlx::query(
        "INSERT INTO reprises_retirees (sub, titre_id) SELECT $1, coalesce(serie_id, id) FROM titres WHERE id = $2
         ON CONFLICT (sub, titre_id) DO UPDATE SET retire_le = now()",
    )
    .bind(p.sub())
    .bind(uuid(&id)?)
    .execute(state.pool())
    .await
    .map_err(bd)?
    .rows_affected();
    if retirees == 0 {
        return Err(introuvable());
    }
    Ok(http::sans_contenu())
}

pub async fn retirer_historique(
    State(state): State<AppState>,
    p: Personne,
    corps: Body,
) -> Result<Response, Response> {
    let titres: Vec<Uuid> = objet(corps)
        .await?
        .get("titles")
        .and_then(Value::as_array)
        .filter(|t| (1..=RETRAITS_MAX).contains(&t.len()))
        .and_then(|t| t.iter().map(|id| id.as_str()?.parse().ok()).collect())
        .ok_or_else(|| invalide("titles requis (1 à 1000 identifiants)"))?;
    sqlx::query("UPDATE vus SET historique = false WHERE sub = $1 AND titre_id = ANY($2)")
        .bind(p.sub())
        .bind(&titres)
        .execute(state.pool())
        .await
        .map_err(bd)?;
    Ok(http::sans_contenu())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bornes() {
        assert_eq!(valider(Some(10.0), Some(100.0)), Ok((10.0, 100.0)));
        assert_eq!(valider(Some(102.0), Some(100.0)), Ok((100.0, 100.0)));
        for (p, d) in [
            (Some(-1.0), Some(10.0)),
            (Some(1.0), Some(0.0)),
            (Some(1.0), None),
            (None, Some(1.0)),
            (Some(90_000.0), Some(10.0)),
            (Some(1.0), Some(100_000.0)),
            (Some(f64::NAN), Some(10.0)),
        ] {
            assert!(valider(p, d).is_err(), "{p:?} {d:?}");
        }
    }

    #[test]
    fn fin_avancee_par_le_generique() {
        assert_eq!(seuil_fin(1000.0, None), 900.0);
        assert_eq!(seuil_fin(1000.0, Some(800.0)), 800.0);
        assert_eq!(seuil_fin(1000.0, Some(950.0)), 900.0);
        assert_eq!(seuil_fin(1000.0, Some(300.0)), 900.0);
        assert_eq!(seuil_fin(1000.0, Some(f64::NAN)), 900.0);
    }
}
