pub mod comparaison;
pub mod empreinte;

use std::path::{Path as CheminFs, PathBuf};

use axum::{
    body::Body,
    extract::{Path, State},
    http::StatusCode,
    response::Response,
};
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::{
    bibliotheque::uuid,
    config::Intro,
    etat::AppState,
    filtre,
    http::{self, bd, horodatage, introuvable, invalide, objet, ok},
};
use comparaison::Segment;
use empreinte::{Outil, Plage};

pub const COMMANDE: &str = "analyser-intro";
const CLE_MODE: &str = "intros_mode";
const EXTENSIONS: [&str; 6] = ["mkv", "mp4", "m4v", "webm", "avi", "mov"];

const SIGNATURES: &str = "SELECT t.serie_id, t.saison,
       md5(coalesce(string_agg(f.id::text || ':' || f.taille::text || ':' || coalesce(extract(epoch FROM f.modifie_le)::text, ''), ',' ORDER BY f.id)
         FILTER (WHERE f.titre_id = t.id), '')) AS signature,
       count(DISTINCT t.id) AS episodes
     FROM titres t JOIN fichiers_titres l ON l.titre_id = t.id JOIN fichiers f ON f.id = l.fichier_id
     WHERE t.genre = 'episode'
     GROUP BY t.serie_id, t.saison";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Manuel,
    Automatique,
}

impl Mode {
    pub fn code(self) -> &'static str {
        match self {
            Mode::Manuel => "manuel",
            Mode::Automatique => "automatique",
        }
    }

    pub fn lire(texte: &str) -> Option<Self> {
        match texte {
            "manuel" => Some(Mode::Manuel),
            "automatique" => Some(Mode::Automatique),
            _ => None,
        }
    }
}

pub async fn mode(pool: &PgPool) -> Result<Mode, sqlx::Error> {
    let v: Option<String> = sqlx::query_scalar("SELECT valeur FROM reglages WHERE cle = $1")
        .bind(CLE_MODE)
        .fetch_optional(pool)
        .await?;
    Ok(v.as_deref().and_then(Mode::lire).unwrap_or(Mode::Manuel))
}

pub async fn regler_mode(pool: &PgPool, mode: Mode) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO reglages (cle, valeur) VALUES ($1, $2)
         ON CONFLICT (cle) DO UPDATE SET valeur = EXCLUDED.valeur",
    )
    .bind(CLE_MODE)
    .bind(mode.code())
    .execute(pool)
    .await
    .map(|_| ())
}

pub async fn oublier_si_change(
    pool: &PgPool,
    chemin: &str,
    taille: i64,
    modifie: Option<DateTime<Utc>>,
) -> Result<(), sqlx::Error> {
    for table in ["intros", "generiques", "empreintes", "empreintes_fin"] {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DELETE FROM {table} WHERE fichier_id = (SELECT id FROM fichiers WHERE chemin = $1
               AND (taille <> $2 OR modifie_le IS DISTINCT FROM $3))"
        )))
        .bind(chemin)
        .bind(taille)
        .bind(modifie)
        .execute(pool)
        .await?;
    }
    Ok(())
}

pub async fn invalider(pool: &PgPool) -> Result<u64, sqlx::Error> {
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "WITH actuelles AS ({SIGNATURES})
         DELETE FROM intros_saisons s
         WHERE s.etat IN ('trouvee', 'rien', 'erreur')
           AND NOT EXISTS (SELECT 1 FROM actuelles a
                           WHERE a.serie_id = s.serie_id AND a.saison = s.saison AND a.signature = s.signature)"
    )))
    .execute(pool)
    .await
    .map(|r| r.rows_affected())
}

pub async fn mettre_en_file(
    pool: &PgPool,
    serie: Option<Uuid>,
    saison: Option<i32>,
    refaire: bool,
) -> Result<u64, sqlx::Error> {
    let conflit = if refaire {
        "DO UPDATE SET etat = 'en_file', erreur = NULL, demande_le = now(), maj = now()
         WHERE intros_saisons.etat NOT IN ('en_file', 'en_cours')"
    } else {
        "DO NOTHING"
    };
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "WITH actuelles AS ({SIGNATURES})
         INSERT INTO intros_saisons (serie_id, saison, etat)
         SELECT serie_id, saison, 'en_file' FROM actuelles
         WHERE ($1::uuid IS NULL OR serie_id = $1) AND ($2::integer IS NULL OR saison = $2)
         ORDER BY serie_id, saison
         ON CONFLICT (serie_id, saison) {conflit}"
    )))
    .bind(serie)
    .bind(saison)
    .execute(pool)
    .await
    .map(|r| r.rows_affected())
}

pub async fn apres_synchro(state: &AppState) {
    let r: Result<(), sqlx::Error> = async {
        invalider(state.pool()).await?;
        if mode(state.pool()).await? == Mode::Automatique
            && mettre_en_file(state.pool(), None, None, false).await? > 0
        {
            state.reveiller_intros();
        }
        Ok(())
    }
    .await;
    if let Err(e) = r {
        tracing::warn!("intros après synchronisation : {e}");
    }
}

pub async fn reprendre(pool: &PgPool) -> Result<u64, sqlx::Error> {
    sqlx::query("UPDATE intros_saisons SET etat = 'en_file', maj = now() WHERE etat = 'en_cours'")
        .execute(pool)
        .await
        .map(|r| r.rows_affected())
}

async fn prendre(pool: &PgPool) -> Result<Option<(Uuid, i32)>, sqlx::Error> {
    let l = sqlx::query(
        "UPDATE intros_saisons SET etat = 'en_cours', maj = now()
         WHERE (serie_id, saison) = (SELECT serie_id, saison FROM intros_saisons WHERE etat = 'en_file'
                                     ORDER BY demande_le, serie_id, saison LIMIT 1 FOR UPDATE SKIP LOCKED)
           AND NOT EXISTS (SELECT 1 FROM intros_saisons WHERE etat = 'en_cours')
         RETURNING serie_id, saison",
    )
    .fetch_optional(pool)
    .await?;
    Ok(l.map(|l| (l.get(0), l.get(1))))
}

struct Episode {
    titre: Uuid,
    fichier: Uuid,
    chemin: String,
    taille: i64,
    modifie: Option<DateTime<Utc>>,
    duree: Option<f64>,
}

type Bornes = Vec<(Uuid, Uuid, Segment)>;

enum Verdict {
    Trouvee {
        intros: Bornes,
        generiques: Bornes,
        estimes: Vec<Uuid>,
    },
    Rien,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Partie {
    Debut,
    Fin,
}

impl Partie {
    fn table(self) -> &'static str {
        match self {
            Partie::Debut => "empreintes",
            Partie::Fin => "empreintes_fin",
        }
    }

    fn plage(self, cfg: &Intro, duree: Option<f64>) -> Option<Plage> {
        match self {
            Partie::Debut => Some(Plage::tete(cfg.analyse)),
            Partie::Fin => Plage::fin(duree?, cfg.analyse_fin),
        }
    }
}

async fn empreinte_de(
    state: &AppState,
    outil: Outil,
    e: &Episode,
    partie: Partie,
) -> Result<(f64, Vec<u32>), String> {
    let cfg = state.config();
    let plage = partie
        .plage(&cfg.intro, e.duree)
        .ok_or("durée du fichier inconnue")?;
    let table = partie.table();
    let condition = match partie {
        Partie::Debut => "",
        Partie::Fin => " AND debut = $4",
    };
    let mut q = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT points FROM {table} WHERE fichier_id = $1 AND taille = $2 AND modifie_le IS NOT DISTINCT FROM $3{condition}"
    )))
    .bind(e.fichier)
    .bind(e.taille)
    .bind(e.modifie);
    if partie == Partie::Fin {
        q = q.bind(plage.debut);
    }
    let connue: Option<Vec<u8>> = q
        .fetch_optional(state.pool())
        .await
        .map_err(|e| format!("base : {e}"))?;
    if let Some(octets) = connue {
        return Ok((plage.debut, empreinte::depuis_octets(&octets)));
    }
    let points = empreinte::extraire(
        &cfg.ffmpeg,
        &cfg.intro,
        outil,
        CheminFs::new(&e.chemin),
        plage,
    )
    .await?;
    let requete = match partie {
        Partie::Debut => {
            "INSERT INTO empreintes (fichier_id, taille, modifie_le, points) VALUES ($1, $2, $3, $4)
             ON CONFLICT (fichier_id) DO UPDATE SET taille = EXCLUDED.taille, modifie_le = EXCLUDED.modifie_le,
               points = EXCLUDED.points, cree_le = now()"
        }
        Partie::Fin => {
            "INSERT INTO empreintes_fin (fichier_id, taille, modifie_le, points, debut) VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (fichier_id) DO UPDATE SET taille = EXCLUDED.taille, modifie_le = EXCLUDED.modifie_le,
               points = EXCLUDED.points, debut = EXCLUDED.debut, cree_le = now()"
        }
    };
    let mut q = sqlx::query(requete)
        .bind(e.fichier)
        .bind(e.taille)
        .bind(e.modifie)
        .bind(empreinte::en_octets(&points));
    if partie == Partie::Fin {
        q = q.bind(plage.debut);
    }
    q.execute(state.pool())
        .await
        .map_err(|e| format!("base : {e}"))?;
    Ok((plage.debut, points))
}

async fn signature_de(pool: &PgPool, serie: Uuid, saison: i32) -> Result<String, sqlx::Error> {
    let s: Option<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT signature FROM ({SIGNATURES}) a WHERE serie_id = $1 AND saison = $2"
    )))
    .bind(serie)
    .bind(saison)
    .fetch_optional(pool)
    .await?;
    Ok(s.unwrap_or_default())
}

pub fn decaler(segments: Vec<Option<Segment>>, debuts: &[f64]) -> Vec<Option<Segment>> {
    segments
        .into_iter()
        .zip(debuts)
        .map(|(s, d)| {
            s.map(|s| Segment {
                debut: s.debut + d,
                fin: s.fin + d,
            })
        })
        .collect()
}

pub fn apres_intro(generique: Option<Segment>, intro: Option<Segment>) -> Option<Segment> {
    generique.filter(|g| intro.is_none_or(|i| g.debut >= i.fin))
}

pub fn estimer(
    generiques: &[Option<Segment>],
    intros: &[Option<Segment>],
    durees: &[Option<f64>],
) -> Vec<Option<Segment>> {
    let restes: Vec<f64> = generiques
        .iter()
        .zip(durees)
        .filter_map(|(g, d)| Some((*d)? - (*g)?.debut))
        .filter(|r| *r > 0.0)
        .collect();
    if restes.len() < 3 || restes.len() * 2 < generiques.len() {
        return vec![None; generiques.len()];
    }
    let reste = restes.into_iter().fold(f64::INFINITY, f64::min);
    generiques
        .iter()
        .zip(intros)
        .zip(durees)
        .map(|((g, intro), duree)| {
            let fin = duree.filter(|d| g.is_none() && *d > reste)?;
            let estime = Segment {
                debut: fin - reste,
                fin,
            };
            apres_intro(Some(estime), *intro)
        })
        .collect()
}

async fn comparer_partie(
    state: &AppState,
    outil: Outil,
    episodes: &[&Episode],
    partie: Partie,
) -> Result<Vec<Option<Segment>>, String> {
    let mut lus: Vec<(usize, f64, Vec<u32>)> = Vec::new();
    let mut echecs = 0usize;
    for (n, e) in episodes.iter().enumerate() {
        match empreinte_de(state, outil, e, partie).await {
            Ok((debut, p)) => lus.push((n, debut, p)),
            Err(m) => {
                echecs += 1;
                tracing::warn!(
                    "empreinte {} de {} impossible : {m}",
                    if partie == Partie::Debut {
                        "du début"
                    } else {
                        "de la fin"
                    },
                    filtre::nom_de_fichier(&e.chemin)
                );
            }
        }
    }
    if lus.len() < 2 {
        return Err(format!(
            "empreinte audio impossible pour {echecs} épisode(s) sur {}",
            episodes.len()
        ));
    }
    let cfg = &state.config().intro;
    let reglages = match partie {
        Partie::Debut => cfg.reglages(),
        Partie::Fin => cfg.reglages_fin(),
    };
    let debuts: Vec<f64> = lus.iter().map(|(_, d, _)| *d).collect();
    let empreintes: Vec<Vec<u32>> = lus.iter().map(|(_, _, p)| p.clone()).collect();
    let segments =
        tokio::task::spawn_blocking(move || comparaison::analyser(&empreintes, &reglages))
            .await
            .map_err(|_| "comparaison interrompue".to_string())?;
    let mut tous = vec![None; episodes.len()];
    for ((n, _, _), s) in lus.iter().zip(decaler(segments, &debuts)) {
        tous[*n] = s;
    }
    Ok(tous)
}

async fn analyser_saison(state: &AppState, serie: Uuid, saison: i32) -> Result<Verdict, String> {
    let base = |e: sqlx::Error| format!("base : {e}");
    let lignes = sqlx::query(
        "SELECT titre, fichier, chemin, taille, modifie_le, duree FROM (
           SELECT DISTINCT ON (t.id) t.id AS titre, t.episode, f.id AS fichier, f.chemin, f.taille, f.modifie_le,
             coalesce(CASE WHEN jsonb_typeof(f.infos->'duree') = 'number' THEN (f.infos->>'duree')::double precision END, t.duree) AS duree
           FROM titres t JOIN fichiers_titres l ON l.titre_id = t.id JOIN fichiers f ON f.id = l.fichier_id
           WHERE t.genre = 'episode' AND t.serie_id = $1 AND t.saison = $2
           ORDER BY t.id, f.taille DESC, f.id) e
         ORDER BY episode",
    )
    .bind(serie)
    .bind(saison)
    .fetch_all(state.pool())
    .await
    .map_err(base)?;
    let episodes: Vec<Episode> = lignes
        .iter()
        .map(|l| Episode {
            titre: l.get(0),
            fichier: l.get(1),
            chemin: l.get(2),
            taille: l.get(3),
            modifie: l.get(4),
            duree: l.get(5),
        })
        .collect();
    let mut uniques: Vec<&Episode> = Vec::new();
    for e in &episodes {
        if uniques.iter().all(|u| u.fichier != e.fichier) {
            uniques.push(e);
        }
    }
    if uniques.len() < 2 {
        return Ok(Verdict::Rien);
    }
    let outil = state
        .outil_empreinte()
        .await
        .ok_or("Chromaprint indisponible : ni muxer chromaprint dans ffmpeg, ni fpcalc")?;
    let intros = comparer_partie(state, outil, &uniques, Partie::Debut).await?;
    let generiques = match comparer_partie(state, outil, &uniques, Partie::Fin).await {
        Ok(g) => g,
        Err(m) => {
            tracing::warn!("génériques de la saison {saison} : {m}");
            vec![None; uniques.len()]
        }
    };
    let bornes = |segments: Vec<Option<Segment>>| -> Bornes {
        uniques
            .iter()
            .zip(segments)
            .filter_map(|(u, s)| Some((u.fichier, s?)))
            .flat_map(|(fichier, s)| {
                episodes
                    .iter()
                    .filter(move |e| e.fichier == fichier)
                    .map(move |e| (e.titre, fichier, s))
            })
            .collect()
    };
    let generiques: Vec<Option<Segment>> = generiques
        .into_iter()
        .zip(&intros)
        .map(|(g, i)| apres_intro(g, *i))
        .collect();
    let durees: Vec<Option<f64>> = uniques.iter().map(|u| u.duree).collect();
    let estimes = estimer(&generiques, &intros, &durees);
    let (intros, mut generiques, estimes) = (bornes(intros), bornes(generiques), bornes(estimes));
    generiques.extend(&estimes);
    let estimes = estimes.into_iter().map(|(titre, _, _)| titre).collect();
    if intros.is_empty() && generiques.is_empty() {
        Ok(Verdict::Rien)
    } else {
        Ok(Verdict::Trouvee {
            intros,
            generiques,
            estimes,
        })
    }
}

async fn enregistrer(
    pool: &PgPool,
    serie: Uuid,
    saison: i32,
    signature: &str,
    resultat: Result<Verdict, String>,
) -> Result<(), sqlx::Error> {
    let (etat, erreur, intros, generiques, estimes) = match resultat {
        Ok(Verdict::Trouvee {
            intros,
            generiques,
            estimes,
        }) => ("trouvee", None, intros, generiques, estimes),
        Ok(Verdict::Rien) => ("rien", None, Vec::new(), Vec::new(), Vec::new()),
        Err(m) => ("erreur", Some(m), Vec::new(), Vec::new(), Vec::new()),
    };
    let mut tx = pool.begin().await?;
    let maj = sqlx::query(
        "UPDATE intros_saisons SET etat = $3, signature = $4, erreur = $5, maj = now()
         WHERE serie_id = $1 AND saison = $2 AND etat = 'en_cours'",
    )
    .bind(serie)
    .bind(saison)
    .bind(etat)
    .bind(signature)
    .bind(&erreur)
    .execute(&mut *tx)
    .await?;
    if maj.rows_affected() == 0 {
        return tx.rollback().await;
    }
    if etat != "erreur" {
        for (table, trouves) in [("intros", intros), ("generiques", generiques)] {
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "DELETE FROM {table} x USING titres t
                 WHERE x.titre_id = t.id AND t.serie_id = $1 AND t.saison = $2"
            )))
            .bind(serie)
            .bind(saison)
            .execute(&mut *tx)
            .await?;
            for (titre, fichier, s) in trouves {
                sqlx::query(sqlx::AssertSqlSafe(format!(
                    "INSERT INTO {table} (titre_id, fichier_id, debut, fin)
                     SELECT $1, $2, $3, $4 WHERE EXISTS (SELECT 1 FROM fichiers_titres WHERE fichier_id = $2 AND titre_id = $1)"
                )))
                .bind(titre)
                .bind(fichier)
                .bind(s.debut)
                .bind(s.fin)
                .execute(&mut *tx)
                .await?;
            }
        }
        sqlx::query("UPDATE generiques SET estime = true WHERE titre_id = ANY($1)")
            .bind(&estimes)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await
}

pub async fn traiter_file(state: &AppState) {
    loop {
        let (serie, saison) = match prendre(state.pool()).await {
            Ok(Some(s)) => s,
            Ok(None) => return,
            Err(e) => {
                tracing::warn!("file des intros : {e}");
                return;
            }
        };
        let signature = match signature_de(state.pool(), serie, saison).await {
            Ok(s) => s,
            Err(e) => {
                tracing::warn!("file des intros : {e}");
                return;
            }
        };
        let resultat = analyser_saison(state, serie, saison).await;
        if let Err(m) = &resultat {
            tracing::warn!("analyse des intros, saison {saison} : {m}");
        }
        if let Err(e) = enregistrer(state.pool(), serie, saison, &signature, resultat).await {
            tracing::warn!("résultat des intros non enregistré : {e}");
            return;
        }
    }
}

pub async fn travailleur(state: AppState) {
    if let Err(e) = reprendre(state.pool()).await {
        tracing::warn!("reprise de la file des intros : {e}");
    }
    loop {
        traiter_file(&state).await;
        state.attendre_intros().await;
    }
}

pub async fn intro_de(pool: &PgPool, fichier: Uuid) -> Result<Option<Segment>, sqlx::Error> {
    segment_de(pool, "intros", fichier).await
}

pub async fn generique_de(pool: &PgPool, fichier: Uuid) -> Result<Option<Segment>, sqlx::Error> {
    segment_de(pool, "generiques", fichier).await
}

async fn segment_de(
    pool: &PgPool,
    table: &str,
    fichier: Uuid,
) -> Result<Option<Segment>, sqlx::Error> {
    let l = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT debut, fin FROM {table} WHERE fichier_id = $1"
    )))
    .bind(fichier)
    .fetch_optional(pool)
    .await?;
    Ok(l.map(|l| Segment {
        debut: l.get(0),
        fin: l.get(1),
    }))
}

pub fn en_json(s: Option<Segment>) -> Value {
    let arrondi = |v: f64| (v * 10.0).round() / 10.0;
    s.map_or(
        Value::Null,
        |s| json!({ "debut": arrondi(s.debut), "fin": arrondi(s.fin) }),
    )
}

pub async fn liste(State(state): State<AppState>) -> Result<Response, Response> {
    let lignes = sqlx::query(sqlx::AssertSqlSafe(format!(
        "WITH actuelles AS ({SIGNATURES})
         SELECT s.id, s.titre, s.annee, a.saison, a.episodes, i.etat, i.erreur, i.maj,
           (SELECT count(*) FROM intros x JOIN titres e ON e.id = x.titre_id
            WHERE e.serie_id = s.id AND e.saison = a.saison) AS trouves,
           (SELECT count(*) FROM generiques x JOIN titres e ON e.id = x.titre_id
            WHERE e.serie_id = s.id AND e.saison = a.saison) AS generiques
         FROM actuelles a
         JOIN titres s ON s.id = a.serie_id
         LEFT JOIN intros_saisons i ON i.serie_id = a.serie_id AND i.saison = a.saison
         ORDER BY lower(s.titre), s.id, a.saison"
    )))
    .fetch_all(state.pool())
    .await
    .map_err(bd)?;
    let mut series: Vec<Value> = Vec::new();
    for l in &lignes {
        let id: Uuid = l.get(0);
        let saison = json!({
            "number": l.get::<i32, _>(3),
            "episodes": l.get::<i64, _>(4),
            "found": l.get::<i64, _>(8),
            "outros": l.get::<i64, _>(9),
            "state": l.get::<Option<String>, _>(5).unwrap_or_else(|| "jamais".into()),
            "error": l.get::<Option<String>, _>(6),
            "updated_at": l.get::<Option<DateTime<Utc>>, _>(7).as_ref().map(horodatage),
        });
        match series.last_mut() {
            Some(s) if s["id"] == json!(id) => {
                if let Some(a) = s["seasons"].as_array_mut() {
                    a.push(saison);
                }
            }
            _ => series.push(json!({
                "id": id,
                "title": l.get::<String, _>(1),
                "year": l.get::<Option<i32>, _>(2),
                "seasons": [saison],
            })),
        }
    }
    Ok(ok(&json!({
        "mode": mode(state.pool()).await.map_err(bd)?.code(),
        "available": state.outil_empreinte().await.is_some(),
        "items": series,
    })))
}

pub async fn detail(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Response, Response> {
    let id = uuid(&id)?;
    serie_existe(state.pool(), id).await?;
    let lignes = sqlx::query(
        "SELECT t.id, t.saison, t.episode, t.titre,
           (SELECT coalesce(CASE WHEN jsonb_typeof(f.infos->'duree') = 'number' THEN (f.infos->>'duree')::double precision END, t.duree)
            FROM fichiers f JOIN fichiers_titres l ON l.fichier_id = f.id
            WHERE l.titre_id = t.id ORDER BY f.taille DESC, f.id LIMIT 1) AS duree,
           i.debut, i.fin, g.debut, g.fin, g.estime
         FROM titres t
         LEFT JOIN intros i ON i.titre_id = t.id
         LEFT JOIN generiques g ON g.titre_id = t.id
         WHERE t.genre = 'episode' AND t.serie_id = $1 AND EXISTS (SELECT 1 FROM fichiers_titres f WHERE f.titre_id = t.id)
         ORDER BY t.saison, t.episode",
    )
    .bind(id)
    .fetch_all(state.pool())
    .await
    .map_err(bd)?;
    let segment = |debut: Option<f64>, fin: Option<f64>| {
        en_json(debut.zip(fin).map(|(debut, fin)| Segment { debut, fin }))
    };
    let mut saisons: Vec<Value> = Vec::new();
    for l in &lignes {
        let numero: i32 = l.get(1);
        let episode = json!({
            "id": l.get::<Uuid, _>(0),
            "number": l.get::<i32, _>(2),
            "title": l.get::<String, _>(3),
            "duration": l.get::<Option<f64>, _>(4).map(|d| d.round()),
            "intro": segment(l.get(5), l.get(6)),
            "outro": segment(l.get(7), l.get(8)),
            "outro_estimated": l.get::<Option<bool>, _>(9).unwrap_or(false),
        });
        match saisons.last_mut() {
            Some(s) if s["number"] == json!(numero) => {
                if let Some(a) = s["episodes"].as_array_mut() {
                    a.push(episode);
                }
            }
            _ => saisons.push(json!({ "number": numero, "episodes": [episode] })),
        }
    }
    Ok(ok(&json!({ "id": id, "seasons": saisons })))
}

pub async fn changer_mode(
    State(state): State<AppState>,
    corps: Body,
) -> Result<Response, Response> {
    let corps = objet(corps).await?;
    let m = corps
        .get("mode")
        .and_then(Value::as_str)
        .and_then(Mode::lire)
        .ok_or_else(|| invalide("mode attendu : manuel ou automatique"))?;
    regler_mode(state.pool(), m).await.map_err(bd)?;
    if m == Mode::Automatique
        && mettre_en_file(state.pool(), None, None, false)
            .await
            .map_err(bd)?
            > 0
    {
        state.reveiller_intros();
    }
    Ok(ok(&json!({ "mode": m.code() })))
}

async fn serie_existe(pool: &PgPool, id: Uuid) -> Result<(), Response> {
    let existe: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM titres WHERE id = $1 AND genre = 'serie')",
    )
    .bind(id)
    .fetch_one(pool)
    .await
    .map_err(bd)?;
    if existe { Ok(()) } else { Err(introuvable()) }
}

pub async fn analyser(
    State(state): State<AppState>,
    Path(id): Path<String>,
    corps: Body,
) -> Result<Response, Response> {
    let id = uuid(&id)?;
    let corps = objet(corps).await?;
    let saison = match corps.get("season") {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            v.as_i64()
                .and_then(|n| i32::try_from(n).ok())
                .filter(|n| *n > 0)
                .ok_or_else(|| invalide("saison invalide"))?,
        ),
    };
    serie_existe(state.pool(), id).await?;
    let n = mettre_en_file(state.pool(), Some(id), saison, true)
        .await
        .map_err(bd)?;
    if n > 0 {
        state.reveiller_intros();
    }
    Ok(http::json(StatusCode::ACCEPTED, &json!({ "queued": n })))
}

pub async fn effacer(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Response, Response> {
    let id = uuid(&id)?;
    serie_existe(state.pool(), id).await?;
    let mut tx = state.pool().begin().await.map_err(bd)?;
    for requete in [
        "DELETE FROM intros i USING titres t WHERE i.titre_id = t.id AND t.serie_id = $1",
        "DELETE FROM generiques g USING titres t WHERE g.titre_id = t.id AND t.serie_id = $1",
        "DELETE FROM empreintes e USING fichiers_titres f, titres t
         WHERE e.fichier_id = f.fichier_id AND f.titre_id = t.id AND t.serie_id = $1",
        "DELETE FROM empreintes_fin e USING fichiers_titres f, titres t
         WHERE e.fichier_id = f.fichier_id AND f.titre_id = t.id AND t.serie_id = $1",
        "DELETE FROM intros_saisons WHERE serie_id = $1",
    ] {
        sqlx::query(requete)
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(bd)?;
    }
    tx.commit().await.map_err(bd)?;
    Ok(http::sans_contenu())
}

fn videos(dossier: &CheminFs) -> Result<Vec<PathBuf>, String> {
    let mut fichiers: Vec<PathBuf> = std::fs::read_dir(dossier)
        .map_err(|e| format!("dossier illisible : {e}"))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
        })
        .collect();
    fichiers.sort();
    Ok(fichiers)
}

pub fn horaire(secondes: f64) -> String {
    let dixiemes = (secondes.max(0.0) * 10.0).round() as u64;
    format!(
        "{:02}:{:02}.{}",
        dixiemes / 600,
        dixiemes / 10 % 60,
        dixiemes % 10
    )
}

pub fn rapport(noms: &[String], segments: &[Option<Segment>], quoi: &str) -> String {
    let largeur = noms.iter().map(|n| n.chars().count()).max().unwrap_or(0);
    let mut texte = String::new();
    for (nom, s) in noms.iter().zip(segments) {
        let bornes = match s {
            Some(s) => format!(
                "{} → {} ({:.0} s)",
                horaire(s.debut),
                horaire(s.fin),
                s.fin - s.debut
            ),
            None => "rien trouvé".into(),
        };
        let marge = " ".repeat(largeur - nom.chars().count());
        texte.push_str(&format!("{nom}{marge}  {bornes}\n"));
    }
    let trouves = segments.iter().filter(|s| s.is_some()).count();
    texte.push_str(&format!(
        "{trouves} {quoi} sur {} épisode(s)\n",
        segments.len()
    ));
    texte
}

pub async fn lancer(
    env: impl Fn(&str) -> Option<String>,
    dossier: Option<String>,
) -> Result<String, String> {
    let dossier = dossier.ok_or(format!(
        "usage : entracte {COMMANDE} <dossier d'une saison>"
    ))?;
    let cfg = Intro::from_env(&env)?;
    let ffmpeg = env("ENTRACTE_FFMPEG")
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| "ffmpeg".into());
    let fichiers = videos(CheminFs::new(&dossier))?;
    if fichiers.len() < 2 {
        return Err(format!(
            "{} fichier(s) vidéo dans ce dossier : il en faut au moins 2",
            fichiers.len()
        ));
    }
    let ffprobe = env("ENTRACTE_FFPROBE")
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| "ffprobe".into());
    let outil = empreinte::outil(&ffmpeg, &cfg.fpcalc)
        .await
        .ok_or("Chromaprint indisponible : ni muxer chromaprint dans ffmpeg, ni fpcalc")?;
    eprintln!("empreintes par {}", outil.nom());
    let mut texte = String::new();
    let mut intros: Vec<(String, Option<Segment>)> = Vec::new();
    for partie in [Partie::Debut, Partie::Fin] {
        let mut noms = Vec::new();
        let mut debuts = Vec::new();
        let mut empreintes = Vec::new();
        for f in &fichiers {
            let nom = f
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let duree = match partie {
                Partie::Debut => None,
                Partie::Fin => crate::ffprobe::analyser(&ffprobe, f)
                    .await
                    .ok()
                    .and_then(|a| a.duree),
            };
            let Some(plage) = partie.plage(&cfg, duree) else {
                eprintln!("{nom} : durée inconnue, fin ignorée");
                continue;
            };
            let debut = std::time::Instant::now();
            match empreinte::extraire(&ffmpeg, &cfg, outil, f, plage).await {
                Ok(p) => {
                    eprintln!(
                        "{nom} : {} points à partir de {} en {:.1} s",
                        p.len(),
                        horaire(plage.debut),
                        debut.elapsed().as_secs_f64()
                    );
                    noms.push(nom);
                    debuts.push(plage.debut);
                    empreintes.push(p);
                }
                Err(m) => eprintln!("{nom} : empreinte impossible ({m})"),
            }
        }
        if empreintes.len() < 2 {
            if partie == Partie::Debut {
                return Err("moins de 2 empreintes : aucune comparaison possible".into());
            }
            texte.push_str("génériques : moins de 2 empreintes, aucune comparaison possible\n");
            continue;
        }
        let reglages = match partie {
            Partie::Debut => cfg.reglages(),
            Partie::Fin => cfg.reglages_fin(),
        };
        let debut = std::time::Instant::now();
        let segments =
            tokio::task::spawn_blocking(move || comparaison::analyser(&empreintes, &reglages))
                .await
                .map_err(|_| "comparaison interrompue".to_string())?;
        eprintln!("comparaison en {:.1} s", debut.elapsed().as_secs_f64());
        let mut segments = decaler(segments, &debuts);
        match partie {
            Partie::Debut => {
                intros = noms.iter().cloned().zip(segments.iter().copied()).collect();
                texte.push_str(&rapport(&noms, &segments, "intro(s)"));
            }
            Partie::Fin => {
                for (nom, g) in noms.iter().zip(segments.iter_mut()) {
                    let intro = intros.iter().find(|(n, _)| n == nom).and_then(|(_, i)| *i);
                    *g = apres_intro(*g, intro);
                }
                texte.push_str(&rapport(&noms, &segments, "générique(s)"));
            }
        }
    }
    Ok(texte)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rapport_et_horaires() {
        assert_eq!(horaire(0.0), "00:00.0");
        assert_eq!(horaire(83.46), "01:23.5");
        assert_eq!(horaire(-3.0), "00:00.0");
        let r = rapport(
            &["S01E01.mkv".into(), "S01E02 long.mkv".into()],
            &[
                Some(Segment {
                    debut: 62.0,
                    fin: 121.5,
                }),
                None,
            ],
            "intro(s)",
        );
        assert_eq!(
            r,
            "S01E01.mkv       01:02.0 → 02:01.5 (60 s)\nS01E02 long.mkv  rien trouvé\n1 intro(s) sur 2 épisode(s)\n"
        );
    }

    #[test]
    fn generiques_places_dans_l_episode() {
        let s = |debut: f64, fin: f64| Segment { debut, fin };
        assert_eq!(
            decaler(vec![Some(s(10.0, 70.0)), None], &[2280.0, 2300.0]),
            vec![Some(s(2290.0, 2350.0)), None]
        );
        assert_eq!(apres_intro(Some(s(50.0, 80.0)), Some(s(10.0, 60.0))), None);
        assert_eq!(
            apres_intro(Some(s(60.0, 80.0)), Some(s(10.0, 60.0))),
            Some(s(60.0, 80.0))
        );
        assert_eq!(apres_intro(Some(s(5.0, 30.0)), None), Some(s(5.0, 30.0)));
        assert_eq!(apres_intro(None, Some(s(10.0, 60.0))), None);
    }

    #[test]
    fn generique_manquant_estime_au_plus_tard() {
        let s = |debut: f64, fin: f64| Some(Segment { debut, fin });
        let trouves = [s(960.0, 995.0), s(955.0, 1000.0), s(1010.0, 1045.0), None];
        let durees = [Some(1000.0), Some(1000.0), Some(1050.0), Some(1200.0)];
        assert_eq!(
            estimer(&trouves, &[None; 4], &durees),
            vec![None, None, None, s(1160.0, 1200.0)]
        );
        let durees_inconnues = [Some(1000.0), Some(1000.0), Some(1050.0), None];
        assert_eq!(
            estimer(&trouves, &[None; 4], &durees_inconnues),
            vec![None; 4]
        );
        let peu = [trouves[0], trouves[1], None, None];
        assert_eq!(estimer(&peu, &[None; 4], &durees), vec![None; 4]);
        let intro = [None, None, None, s(1100.0, 1170.0)];
        assert_eq!(estimer(&trouves, &intro, &durees), vec![None; 4]);
    }

    #[test]
    fn modes() {
        assert_eq!(Mode::lire("automatique"), Some(Mode::Automatique));
        assert_eq!(Mode::lire(Mode::Manuel.code()), Some(Mode::Manuel));
        assert_eq!(Mode::lire("auto"), None);
        assert_eq!(en_json(None), Value::Null);
        assert_eq!(
            en_json(Some(Segment {
                debut: 12.34,
                fin: 71.06
            })),
            json!({ "debut": 12.3, "fin": 71.1 })
        );
    }
}
