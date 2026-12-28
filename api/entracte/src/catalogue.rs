use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use chrono::{DateTime, Utc};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::{
    arr::{self, FichierArr, SerieSonarr},
    config::chemin_local,
    etat::AppState,
    ffprobe::{self, Analyse},
    filtre,
    tmdb::{EpisodeTmdb, Fiche, Tmdb},
};

const FRAICHEUR_METADONNEES: chrono::Duration = chrono::Duration::days(7);
const REANALYSES_PAR_PASSE: usize = 50;
const ATTENTE_ERREURS_MAX: Duration = Duration::from_secs(120);
const SERIES_CITEES: usize = 3;

pub async fn noter(pool: &PgPool, source: &str, erreur: Option<&str>) {
    let r = sqlx::query(
        "INSERT INTO synchronisations (source, reussie_le, essai_le, erreur)
         VALUES ($1, CASE WHEN $2::text IS NULL THEN now() END, now(), $2)
         ON CONFLICT (source) DO UPDATE SET essai_le = now(), erreur = $2,
           reussie_le = CASE WHEN $2::text IS NULL THEN now() ELSE synchronisations.reussie_le END",
    )
    .bind(source)
    .bind(erreur)
    .execute(pool)
    .await;
    if let Err(e) = r {
        tracing::warn!("synchronisation {source} non notée : {e}");
    }
    if let Some(e) = erreur {
        tracing::warn!("synchronisation {source} : {e}");
    }
}

struct Synchro<'a> {
    state: &'a AppState,
    tmdb_en_erreur: Option<String>,
    saisons: HashMap<(i64, i32), Vec<EpisodeTmdb>>,
    lus: usize,
    inaccessibles: usize,
    reanalyses: usize,
}

fn perime(date: Option<DateTime<Utc>>) -> bool {
    date.is_none_or(|d| Utc::now() - d > FRAICHEUR_METADONNEES)
}

impl Synchro<'_> {
    fn pool(&self) -> &PgPool {
        self.state.pool()
    }

    fn tmdb(&self) -> Tmdb<'_> {
        Tmdb::new(self.state.config(), self.state.http())
    }

    async fn fiche(&mut self, film: bool, tmdb_id: i64) -> Option<Fiche> {
        let t = self.tmdb();
        if !t.configure() {
            return None;
        }
        let r = if film {
            t.film(tmdb_id).await
        } else {
            t.serie(tmdb_id).await
        };
        match r {
            Ok(f) => Some(f),
            Err(crate::tmdb::Erreur::Introuvable) => None,
            Err(e) => {
                self.tmdb_en_erreur = Some(e.to_string());
                None
            }
        }
    }

    async fn titre_principal(
        &mut self,
        genre: &str,
        tmdb_id: i64,
        titre: &str,
        annee: Option<i32>,
        source_id: i64,
    ) -> Result<Uuid, sqlx::Error> {
        let colonne = if genre == "film" {
            "radarr_id"
        } else {
            "sonarr_id"
        };
        let ligne = sqlx::query(sqlx::AssertSqlSafe(format!(
            "INSERT INTO titres (genre, tmdb_id, titre, annee, {colonne}) VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (genre, tmdb_id) WHERE genre <> 'episode' DO UPDATE SET {colonne} = EXCLUDED.{colonne}
             RETURNING id, metadonnees_le"
        )))
        .bind(genre)
        .bind(tmdb_id)
        .bind(titre)
        .bind(annee)
        .bind(source_id)
        .fetch_one(self.pool())
        .await?;
        let id: Uuid = ligne.get(0);
        if perime(ligne.get(1))
            && let Some(f) = self.fiche(genre == "film", tmdb_id).await
        {
            self.appliquer_fiche(id, &f).await?;
            if genre == "serie" {
                for s in &f.saisons {
                    sqlx::query(
                        "INSERT INTO saisons (serie_id, numero, titre, episodes, affiche) VALUES ($1, $2, $3, $4, $5)
                         ON CONFLICT (serie_id, numero) DO UPDATE SET titre = EXCLUDED.titre,
                           episodes = EXCLUDED.episodes, affiche = EXCLUDED.affiche",
                    )
                    .bind(id)
                    .bind(s.numero)
                    .bind(&s.titre)
                    .bind(s.episodes)
                    .bind(&s.affiche)
                    .execute(self.pool())
                    .await?;
                }
            }
            if let Some(a) = &f.affiche {
                crate::images::precharger(self.state, a).await;
            }
        }
        Ok(id)
    }

    async fn appliquer_fiche(&self, id: Uuid, f: &Fiche) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE titres SET titre = CASE WHEN $2 = '' THEN titre ELSE $2 END, titre_original = $3,
               annee = coalesce($4, annee), resume = $5, genres = $6, affiche = $7, fond = $8,
               duree = coalesce(duree, $9), metadonnees_le = now()
             WHERE id = $1",
        )
        .bind(id)
        .bind(&f.titre)
        .bind(&f.titre_original)
        .bind(f.annee)
        .bind(&f.resume)
        .bind(&f.genres)
        .bind(&f.affiche)
        .bind(&f.fond)
        .bind(f.duree)
        .execute(self.pool())
        .await
        .map(|_| ())
    }

    async fn episode(
        &mut self,
        serie: Uuid,
        tmdb_serie: i64,
        saison: i32,
        numero: i32,
        titre: &str,
    ) -> Result<Uuid, sqlx::Error> {
        let ligne = sqlx::query(
            "INSERT INTO titres (genre, tmdb_id, serie_id, saison, episode, titre) VALUES ('episode', $1, $2, $3, $4, $5)
             ON CONFLICT (serie_id, saison, episode) WHERE genre = 'episode' DO UPDATE SET tmdb_id = EXCLUDED.tmdb_id
             RETURNING id, metadonnees_le",
        )
        .bind(tmdb_serie)
        .bind(serie)
        .bind(saison)
        .bind(numero)
        .bind(if titre.is_empty() { format!("Épisode {numero}") } else { titre.to_string() })
        .fetch_one(self.pool())
        .await?;
        let id: Uuid = ligne.get(0);
        if perime(ligne.get(1)) {
            if !self.saisons.contains_key(&(tmdb_serie, saison)) && self.tmdb().configure() {
                match self.tmdb().saison(tmdb_serie, saison).await {
                    Ok(e) => {
                        self.saisons.insert((tmdb_serie, saison), e);
                    }
                    Err(crate::tmdb::Erreur::Introuvable) => {
                        self.saisons.insert((tmdb_serie, saison), Vec::new());
                    }
                    Err(e) => self.tmdb_en_erreur = Some(e.to_string()),
                }
            }
            if let Some(e) = self
                .saisons
                .get(&(tmdb_serie, saison))
                .and_then(|l| l.iter().find(|e| e.numero == numero))
            {
                let f = Fiche {
                    titre: e.titre.clone(),
                    resume: e.resume.clone(),
                    fond: e.image.clone(),
                    duree: e.duree,
                    ..Fiche::default()
                };
                self.appliquer_fiche(id, &f).await?;
            }
        }
        Ok(id)
    }

    fn medias_absents(&mut self) -> Result<(), String> {
        let tous = self.inaccessibles > 0 && self.inaccessibles == self.lus;
        self.lus = 0;
        self.inaccessibles = 0;
        if tous {
            return Err(
                "dossier des médias inaccessible : aucun fichier lisible, rien n'est retiré".into(),
            );
        }
        Ok(())
    }

    async fn fichier(&mut self, titres: &[Uuid], f: &FichierArr) -> Result<bool, sqlx::Error> {
        let etat = self.state.clone();
        let distant = f.chemin.clone();
        let local = tokio::task::spawn_blocking(move || {
            chemin_local(&etat.config().chemins, &etat.config().medias, &distant)
        })
        .await
        .unwrap_or_default();
        let Some(local) = local else {
            tracing::warn!("fichier hors de ENTRACTE_MEDIAS ignoré : {}", f.chemin);
            self.lus += 1;
            self.inaccessibles += 1;
            return Ok(false);
        };
        let nom = filtre::nom_de_fichier(&local).to_string();
        let pool = self.state.pool().clone();
        let ecarter = |raison: &'static str| {
            let pool = pool.clone();
            let local = local.clone();
            let nom = nom.clone();
            async move {
                sqlx::query("DELETE FROM fichiers WHERE chemin = $1")
                    .bind(&local)
                    .execute(&pool)
                    .await?;
                sqlx::query(
                    "INSERT INTO fichiers_ecartes (chemin, nom, raison) VALUES ($1, $2, $3)
                     ON CONFLICT (chemin) DO UPDATE SET raison = EXCLUDED.raison, nom = EXCLUDED.nom, vu_le = now()",
                )
                .bind(&local)
                .bind(&nom)
                .bind(raison)
                .execute(&pool)
                .await
                .map(|_| false)
            }
        };
        if let Err(r) = filtre::verdict(&local, "mkv,matroska,webm,mp4,m4v,mov,avi", true) {
            return ecarter(r.code()).await;
        }
        self.lus += 1;
        let meta = match tokio::fs::metadata(&local).await {
            Ok(m) if m.is_file() => m,
            _ => {
                self.inaccessibles += 1;
                return Ok(false);
            }
        };
        let taille = i64::try_from(meta.len()).unwrap_or(i64::MAX);
        let modifie: Option<DateTime<Utc>> = meta
            .modified()
            .ok()
            .map(DateTime::<Utc>::from)
            .and_then(|d| DateTime::from_timestamp_micros(d.timestamp_micros()));
        let connu = sqlx::query(
            "SELECT taille, modifie_le, infos, ARRAY(SELECT titre_id FROM fichiers_titres WHERE fichier_id = f.id)
             FROM fichiers f WHERE chemin = $1",
        )
        .bind(&local)
        .fetch_optional(self.pool())
        .await?;
        if let Some(l) = connu
            && l.get::<i64, _>(0) == taille
            && l.get::<Option<DateTime<Utc>>, _>(1) == modifie
            && let Ok(infos) = l.try_get::<sqlx::types::Json<Analyse>, _>(2)
        {
            sqlx::query("UPDATE fichiers SET vu_le = now() WHERE chemin = $1")
                .bind(&local)
                .execute(self.pool())
                .await?;
            let lies: HashSet<Uuid> = l.get::<Vec<Uuid>, _>(3).into_iter().collect();
            if lies != titres.iter().copied().collect() {
                lier(self.pool(), titres, &local).await?;
            }
            self.rafraichir(&local, infos.0).await?;
            return Ok(true);
        }
        let chemin = PathBuf::from(&local);
        let mut analyse = match ffprobe::analyser(&self.state.config().ffprobe, &chemin).await {
            Ok(a) => a,
            Err(e) => {
                tracing::warn!("ffprobe {nom} : {e}");
                return ecarter("analyse_impossible").await;
            }
        };
        if let Err(r) = filtre::verdict(&local, &analyse.conteneur, analyse.video.is_some()) {
            return ecarter(r.code()).await;
        }
        analyse
            .sous_titres
            .extend(ffprobe::sous_titres_externes(Path::new(&local)).await);
        enregistrer_fichier(self.pool(), titres, &local, taille, modifie, &analyse).await?;
        sqlx::query("DELETE FROM fichiers_ecartes WHERE chemin = $1")
            .bind(&local)
            .execute(self.pool())
            .await?;
        Ok(true)
    }

    async fn rafraichir(&mut self, local: &str, infos: Analyse) -> Result<(), sqlx::Error> {
        let chemin = Path::new(local);
        let mut a = infos.clone();
        if a.sous_titres_image.is_none() && self.reanalyses < REANALYSES_PAR_PASSE {
            self.reanalyses += 1;
            match ffprobe::analyser(&self.state.config().ffprobe, chemin).await {
                Ok(nouvelle) if nouvelle.video.is_some() => a = nouvelle,
                Ok(_) => tracing::warn!("ffprobe {local} : aucun flux vidéo, analyse gardée"),
                Err(e) => tracing::warn!("ffprobe {local} : {e}, analyse gardée"),
            }
        }
        a.sous_titres.retain(|s| s.externe.is_none());
        a.sous_titres
            .extend(ffprobe::sous_titres_externes(chemin).await);
        if a == infos {
            return Ok(());
        }
        sqlx::query("UPDATE fichiers SET infos = $2 WHERE chemin = $1")
            .bind(local)
            .bind(sqlx::types::Json(&a))
            .execute(self.pool())
            .await?;
        if a.sous_titres != infos.sous_titres {
            oublier_sous_titres(self.pool(), local).await?;
        }
        Ok(())
    }

    async fn radarr(&mut self) -> Result<(), String> {
        let Some(cfg) = self.state.config().radarr.clone() else {
            return Ok(());
        };
        let debut = Utc::now();
        let films = arr::Client::new(&cfg, self.state.http()).films().await?;
        for f in films {
            let Some(fichier) = &f.fichier else { continue };
            let r: Result<(), sqlx::Error> = async {
                let id = self
                    .titre_principal("film", f.tmdb_id, &f.titre, f.annee, f.id)
                    .await?;
                self.fichier(&[id], fichier).await?;
                Ok(())
            }
            .await;
            r.map_err(|e| format!("base : {e}"))?;
        }
        self.medias_absents()?;
        purger(self.pool(), "film", debut, &[])
            .await
            .map_err(|e| format!("base : {e}"))
    }

    async fn sonarr(&mut self) -> Result<(), String> {
        let Some(cfg) = self.state.config().sonarr.clone() else {
            return Ok(());
        };
        let debut = Utc::now();
        let client = arr::Client::new(&cfg, self.state.http());
        let base = |e: sqlx::Error| format!("base : {e}");
        let mut non_lues: Vec<i64> = Vec::new();
        let mut erreurs: Vec<String> = Vec::new();
        let mut attente = Duration::ZERO;
        for s in client.series().await? {
            let Some(tmdb_id) = s.tmdb_id else {
                non_lues.push(s.id);
                ecarter_serie(self.pool(), &s).await.map_err(base)?;
                continue;
            };
            if attente > ATTENTE_ERREURS_MAX {
                non_lues.push(s.id);
                erreurs.push(format!("{} (Sonarr trop lent)", s.titre));
                continue;
            }
            let essai = Instant::now();
            let mut episodes = match client.episodes(s.id).await {
                Ok(e) => e,
                Err(e) => {
                    attente += essai.elapsed();
                    non_lues.push(s.id);
                    erreurs.push(format!("{} ({e})", s.titre));
                    continue;
                }
            };
            episodes.sort_by_key(|e| (e.saison, e.episode));
            if episodes.iter().all(|e| e.fichier.is_none()) {
                continue;
            }
            let r: Result<(), sqlx::Error> = async {
                let serie = self
                    .titre_principal("serie", tmdb_id, &s.titre, s.annee, s.id)
                    .await?;
                let mut fichiers: Vec<(&FichierArr, Vec<Uuid>)> = Vec::new();
                for e in episodes.iter().filter(|e| e.saison > 0) {
                    let Some(f) = &e.fichier else { continue };
                    let id = self
                        .episode(serie, tmdb_id, e.saison, e.episode, &e.titre)
                        .await?;
                    match fichiers.iter_mut().find(|(g, _)| g.chemin == f.chemin) {
                        Some((_, titres)) => titres.push(id),
                        None => fichiers.push((f, vec![id])),
                    }
                }
                for (f, titres) in fichiers {
                    self.fichier(&titres, f).await?;
                }
                Ok(())
            }
            .await;
            r.map_err(base)?;
        }
        sqlx::query("DELETE FROM fichiers_ecartes WHERE raison = $1 AND vu_le < $2")
            .bind(SERIE_SANS_TMDB)
            .bind(debut)
            .execute(self.pool())
            .await
            .map_err(base)?;
        self.medias_absents()?;
        purger(self.pool(), "episode", debut, &non_lues)
            .await
            .map_err(base)?;
        if erreurs.is_empty() {
            return Ok(());
        }
        let suite = if erreurs.len() > SERIES_CITEES {
            "…"
        } else {
            ""
        };
        Err(format!(
            "{} série(s) non lue(s), rien n'en est retiré : {}{suite}",
            erreurs.len(),
            erreurs[..erreurs.len().min(SERIES_CITEES)].join(", ")
        ))
    }
}

const SERIE_SANS_TMDB: &str = "serie_sans_tmdb";

async fn ecarter_serie(pool: &PgPool, s: &SerieSonarr) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO fichiers_ecartes (chemin, nom, raison) VALUES ($1, $2, $3)
         ON CONFLICT (chemin) DO UPDATE SET nom = EXCLUDED.nom, vu_le = now()",
    )
    .bind(format!("sonarr:{}", s.id))
    .bind(&s.titre)
    .bind(SERIE_SANS_TMDB)
    .execute(pool)
    .await
    .map(|_| ())
}

async fn oublier_sous_titres(pool: &PgPool, chemin: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM sous_titres WHERE fichier_id = (SELECT id FROM fichiers WHERE chemin = $1)",
    )
    .bind(chemin)
    .execute(pool)
    .await
    .map(|_| ())
}

async fn lier(pool: &PgPool, titres: &[Uuid], chemin: &str) -> Result<(), sqlx::Error> {
    for requete in [
        "UPDATE titres t SET duree = coalesce((f.infos->>'duree')::double precision, t.duree) FROM fichiers f
         WHERE f.chemin = $1 AND t.id = ANY($2)
           AND NOT EXISTS (SELECT 1 FROM fichiers_titres l WHERE l.fichier_id = f.id AND l.titre_id = t.id)",
        "UPDATE fichiers SET titre_id = ($2::uuid[])[1] WHERE chemin = $1",
        "DELETE FROM fichiers_episodes l USING fichiers f
         WHERE f.id = l.fichier_id AND f.chemin = $1 AND (l.titre_id = f.titre_id OR l.titre_id <> ALL($2))",
        "INSERT INTO fichiers_episodes (fichier_id, titre_id)
         SELECT f.id, x FROM fichiers f, unnest($2::uuid[]) x WHERE f.chemin = $1 AND x <> f.titre_id
         ON CONFLICT DO NOTHING",
        "INSERT INTO intros (titre_id, fichier_id, debut, fin)
         SELECT x, i.fichier_id, i.debut, i.fin FROM fichiers f JOIN intros i ON i.fichier_id = f.id, unnest($2::uuid[]) x
         WHERE f.chemin = $1 ON CONFLICT DO NOTHING",
        "INSERT INTO generiques (titre_id, fichier_id, debut, fin, estime)
         SELECT x, g.fichier_id, g.debut, g.fin, g.estime FROM fichiers f JOIN generiques g ON g.fichier_id = f.id, unnest($2::uuid[]) x
         WHERE f.chemin = $1 ON CONFLICT DO NOTHING",
    ] {
        sqlx::query(requete)
            .bind(chemin)
            .bind(titres)
            .execute(pool)
            .await?;
    }
    Ok(())
}

pub async fn enregistrer_fichier(
    pool: &PgPool,
    titres: &[Uuid],
    chemin: &str,
    taille: i64,
    modifie: Option<DateTime<Utc>>,
    analyse: &Analyse,
) -> Result<(), sqlx::Error> {
    crate::intros::oublier_si_change(pool, chemin, taille, modifie).await?;
    sqlx::query(
        "INSERT INTO fichiers (titre_id, chemin, taille, modifie_le, infos) VALUES (($1::uuid[])[1], $2, $3, $4, $5)
         ON CONFLICT (chemin) DO UPDATE SET titre_id = EXCLUDED.titre_id, taille = EXCLUDED.taille,
           modifie_le = EXCLUDED.modifie_le, infos = EXCLUDED.infos, vu_le = now()",
    )
    .bind(titres)
    .bind(chemin)
    .bind(taille)
    .bind(modifie)
    .bind(sqlx::types::Json(analyse))
    .execute(pool)
    .await?;
    lier(pool, titres, chemin).await?;
    oublier_sous_titres(pool, chemin).await?;
    sqlx::query("UPDATE titres SET duree = coalesce($2, duree) WHERE id = ANY($1)")
        .bind(titres)
        .bind(analyse.duree)
        .execute(pool)
        .await?;
    Ok(())
}

async fn purger(
    pool: &PgPool,
    genre: &str,
    debut: DateTime<Utc>,
    series_non_lues: &[i64],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM fichiers f USING titres t WHERE f.titre_id = t.id AND t.genre = $1 AND f.vu_le < $2
           AND NOT EXISTS (SELECT 1 FROM titres s WHERE s.id = t.serie_id AND s.sonarr_id = ANY($3))",
    )
    .bind(genre)
    .bind(debut)
    .bind(series_non_lues)
    .execute(pool)
    .await?;
    sqlx::query("DELETE FROM fichiers_ecartes WHERE vu_le < $1 - interval '1 day'")
        .bind(debut)
        .execute(pool)
        .await?;
    recalculer_presence(pool).await
}

pub async fn recalculer_presence(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE titres t SET present = p.present, present_le = CASE WHEN p.present AND NOT t.present THEN now() ELSE t.present_le END
         FROM (SELECT id, EXISTS (SELECT 1 FROM fichiers_titres f WHERE f.titre_id = titres.id) AS present
               FROM titres WHERE genre <> 'serie') p
         WHERE t.id = p.id AND t.present IS DISTINCT FROM p.present",
    )
    .execute(pool)
    .await?;
    sqlx::query(
        "UPDATE titres s SET present = p.present, present_le = CASE WHEN p.present AND NOT s.present THEN now() ELSE s.present_le END
         FROM (SELECT id, EXISTS (SELECT 1 FROM titres e WHERE e.serie_id = titres.id AND e.present) AS present
               FROM titres WHERE genre = 'serie') p
         WHERE s.id = p.id AND s.present IS DISTINCT FROM p.present",
    )
    .execute(pool)
    .await
    .map(|_| ())
}

pub async fn synchroniser(state: &AppState) {
    loop {
        let Ok(verrou) = state.verrou_synchro().try_lock() else {
            state.synchro_a_relancer();
            return;
        };
        state.synchro_relancee();
        passe(state).await;
        drop(verrou);
        if !state.synchro_relancee() {
            break;
        }
    }
}

async fn passe(state: &AppState) {
    let mut s = Synchro {
        state,
        tmdb_en_erreur: None,
        saisons: HashMap::new(),
        lus: 0,
        inaccessibles: 0,
        reanalyses: 0,
    };
    if state.config().radarr.is_some() {
        let r = s.radarr().await;
        noter(state.pool(), "radarr", r.err().as_deref()).await;
    }
    if state.config().sonarr.is_some() {
        let r = s.sonarr().await;
        noter(state.pool(), "sonarr", r.err().as_deref()).await;
    }
    if Tmdb::new(state.config(), state.http()).configure() {
        noter(state.pool(), "tmdb", s.tmdb_en_erreur.as_deref()).await;
    }
    crate::demandes::marquer_disponibles(state).await;
    crate::intros::apres_synchro(state).await;
}
