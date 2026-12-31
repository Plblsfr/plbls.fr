use std::{
    collections::HashMap,
    path::Path,
    process::Command,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{HeaderMap, Request, StatusCode},
};
use serde_json::{Value, json};
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;

use crate::{
    config::{Arr, Config, ModeMateriel, correspondances},
    droits::Droit,
    etat::AppState,
    garde::Garde,
    routes,
    testutil::{BasePostgres, Faux, Requete, faux_avec_entetes, postgres},
};

const RADARR_ID: i64 = 987_654;
const SONARR_ID: i64 = 876_543;

fn ffmpeg_present() -> bool {
    Command::new("ffmpeg")
        .arg("-version")
        .output()
        .is_ok_and(|o| o.status.success())
}

fn generer(dest: &Path, args: &[&str]) {
    std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
    let ok = Command::new("ffmpeg")
        .args(["-nostdin", "-hide_banner", "-loglevel", "error", "-y"])
        .args(args)
        .arg(dest)
        .status()
        .unwrap()
        .success();
    assert!(ok, "génération de {}", dest.display());
}

fn medias() -> &'static Path {
    static DOSSIER: OnceLock<tempfile::TempDir> = OnceLock::new();
    DOSSIER
        .get_or_init(|| {
            let d = tempfile::tempdir().unwrap();
            let r = d.path();
            let srt = r.join("sous-titres.srt");
            std::fs::write(
                &srt,
                "1\n00:00:00,500 --> 00:00:03,000\nBonjour <script>x</script>tout le monde\n",
            )
            .unwrap();
            let srt = srt.to_string_lossy().to_string();
            let video = |taille: &str, duree: &str| {
                vec![
                    "-f".to_string(),
                    "lavfi".into(),
                    "-i".into(),
                    format!("testsrc=size={taille}:rate=24:duration={duree}"),
                    "-f".into(),
                    "lavfi".into(),
                    "-i".into(),
                    format!("sine=frequency=440:duration={duree}"),
                ]
            };
            let mut a = video("1280x720", "8");
            a.extend(
                [
                    "-c:v",
                    "libx264",
                    "-preset",
                    "ultrafast",
                    "-c:a",
                    "aac",
                    "-shortest",
                ]
                .map(String::from),
            );
            generer(
                &r.join("films/Film A (2020)/Film.A.mp4"),
                &a.iter().map(String::as_str).collect::<Vec<_>>(),
            );
            std::fs::write(
                r.join("films/Film A (2020)/Film.A.fr.srt"),
                "1\n00:00:01,000 --> 00:00:02,000\nExterne\n",
            )
            .unwrap();
            std::fs::create_dir_all(r.join("films/Film B")).unwrap();
            std::fs::write(r.join("films/Film B/Film.B.exe.mkv"), b"pas une video").unwrap();
            let mut c = video("640x360", "8");
            c.extend(
                [
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=frequency=880:duration=8",
                    "-i",
                    &srt,
                ]
                .map(String::from),
            );
            c.extend(
                [
                    "-map",
                    "0:v",
                    "-map",
                    "1:a",
                    "-map",
                    "2:a",
                    "-map",
                    "3:s",
                    "-c:v",
                    "libx264",
                    "-preset",
                    "ultrafast",
                    "-c:a",
                    "aac",
                    "-c:s",
                    "srt",
                    "-metadata:s:a:0",
                    "language=fre",
                    "-metadata:s:a:1",
                    "language=eng",
                    "-metadata:s:s:0",
                    "language=fre",
                    "-shortest",
                ]
                .map(String::from),
            );
            generer(
                &r.join("films/Film C/Film.C.mkv"),
                &c.iter().map(String::as_str).collect::<Vec<_>>(),
            );
            for n in 1..=2 {
                let mut e = video("640x360", "4");
                e.extend(
                    [
                        "-c:v",
                        "libx264",
                        "-preset",
                        "ultrafast",
                        "-c:a",
                        "aac",
                        "-shortest",
                    ]
                    .map(String::from),
                );
                generer(
                    &r.join(format!("series/La Serie/S01E0{n}.mkv")),
                    &e.iter().map(String::as_str).collect::<Vec<_>>(),
                );
            }
            d
        })
        .path()
}

#[derive(Default)]
struct Monde {
    films: Vec<Value>,
    radarr_en_panne: bool,
    radarr_ajouts_refuses: bool,
    episodes: Vec<(i64, i64, bool)>,
    sonarr_en_panne: bool,
    dans_le_fichier_precedent: Vec<(i64, i64)>,
    autres_series: Vec<Value>,
    series_en_panne: Vec<i64>,
}

struct Env {
    _base: BasePostgres,
    app: Router,
    state: AppState,
    monde: Arc<Mutex<Monde>>,
    droits: Arc<Mutex<HashMap<String, Vec<&'static str>>>>,
    tmdb_en_panne: Arc<AtomicBool>,
    aegis_en_panne: Arc<AtomicBool>,
    radarr: Faux,
    sonarr: Faux,
    tmdb: Faux,
    _gateway: Faux,
    _aegis: Faux,
    _transcodage: tempfile::TempDir,
}

fn film_radarr(tmdb: i64, titre: &str, chemin: Option<&str>) -> Value {
    let mut v = json!({ "id": RADARR_ID + tmdb, "tmdbId": tmdb, "title": titre, "year": 2020 });
    if let Some(c) = chemin {
        v["movieFile"] = json!({ "id": 5, "path": c, "size": 1000 });
    }
    v
}

fn reponse_tmdb(r: &Requete, panne: &AtomicBool) -> (u16, Vec<(&'static str, String)>, Vec<u8>) {
    if panne.load(Ordering::SeqCst) {
        return (503, vec![], vec![]);
    }
    let corps = |v: Value| {
        (
            200,
            vec![("content-type", "application/json".to_string())],
            v.to_string().into_bytes(),
        )
    };
    if let Some(nom) = r.chemin.strip_prefix("/t/p/w342/") {
        return (
            200,
            vec![("content-type", "image/jpeg".to_string())],
            format!("IMG-{nom}").into_bytes(),
        );
    }
    match r.chemin.as_str() {
        "/3/movie/101" => corps(
            json!({"title": "Film A", "release_date": "2020-01-01", "overview": "Un film", "genres": [{"name": "Drame"}], "poster_path": "/a101.jpg", "backdrop_path": "/f101.jpg", "runtime": 90}),
        ),
        "/3/movie/103" => corps(
            json!({"title": "Film C", "release_date": "2022-03-03", "genres": [{"name": "Comédie"}], "poster_path": "/a103.jpg"}),
        ),
        "/3/tv/201" => corps(
            json!({"name": "La Série", "first_air_date": "2019-01-01", "poster_path": "/s201.jpg", "genres": [{"name": "Drame"}],
            "seasons": [{"season_number": 0, "name": "Bonus", "episode_count": 1}, {"season_number": 1, "name": "Saison 1", "episode_count": 2}, {"season_number": 2, "name": "Saison 2", "episode_count": 3}],
            "external_ids": {"tvdb_id": 3201}}),
        ),
        "/3/tv/201/season/1" => corps(
            json!({"episodes": [{"episode_number": 1, "name": "Pilote", "runtime": 40}, {"episode_number": 2, "name": "Suite", "still_path": "/e2.jpg"}]}),
        ),
        "/3/genre/movie/list" => {
            corps(json!({"genres": [{"id": 18, "name": "Drame"}, {"id": 27, "name": "Horreur"}]}))
        }
        "/3/genre/tv/list" => corps(
            json!({"genres": [{"id": 18, "name": "Drame"}, {"id": 10765, "name": "Science-Fiction & Fantastique"}]}),
        ),
        "/3/discover/movie" => corps(json!({"total_pages": 2, "results": [
            {"id": 101, "title": "Film A", "release_date": "2020-01-01", "genre_ids": [18]},
            {"id": 103, "title": "Film C", "release_date": "2022-03-03", "overview": "Un film absent", "genre_ids": [27], "poster_path": "/a103.jpg", "backdrop_path": "/f103.jpg"}]})),
        "/3/discover/tv" => corps(json!({"total_pages": 1, "results": [
            {"id": 201, "name": "La Série", "first_air_date": "2019-01-01", "genre_ids": [10765]}]})),
        "/search/shows" => corps(json!([{"score": 0.9, "show": {"name": "Daredevil"}}])),
        "/3/search/multi" if r.query.contains("query=dardevil") => corps(json!({"results": [
            {"media_type": "movie", "id": 900, "title": "Dark Devil", "popularity": 1.0}]})),
        "/3/search/multi" if r.query.contains("query=Daredevil") => corps(json!({"results": [
            {"media_type": "tv", "id": 61889, "name": "Marvel's Daredevil", "original_name": "Marvel's Daredevil", "popularity": 90.0},
            {"media_type": "movie", "id": 9480, "title": "Daredevil", "release_date": "2003-02-14", "popularity": 20.0},
            {"media_type": "movie", "id": 901, "title": "Sans rapport", "popularity": 99.0}]})),
        "/3/search/multi" => corps(json!({"results": [
            {"media_type": "movie", "id": 101, "title": "Film A", "release_date": "2020-01-01", "poster_path": "/a101.jpg"},
            {"media_type": "movie", "id": 103, "title": "Film C", "release_date": "2022-03-03", "poster_path": "/a103.jpg"},
            {"media_type": "tv", "id": 201, "name": "La Série", "first_air_date": "2019-01-01"},
            {"media_type": "person", "id": 9, "name": "Quelqu'un"}]})),
        _ => (404, vec![], vec![]),
    }
}

fn reponse_radarr(r: &Requete, m: &Mutex<Monde>) -> (u16, Vec<u8>) {
    let m = m.lock().unwrap();
    if m.radarr_en_panne {
        return (500, vec![]);
    }
    let corps = |v: Value| (200, v.to_string().into_bytes());
    match (r.methode.as_str(), r.chemin.as_str()) {
        ("GET", "/api/v3/movie") => corps(json!(m.films)),
        ("GET", "/api/v3/movie/lookup/tmdb") => {
            corps(json!({"title": "Film C", "tmdbId": 103, "year": 2022}))
        }
        ("GET", "/api/v3/qualityprofile") => {
            corps(json!([{"id": 7, "name": "HD-1080p"}, {"id": 9, "name": "Ultra-HD"}]))
        }
        ("GET", "/api/v3/rootfolder") => corps(
            json!([{"path": "/movies", "freeSpace": 5000}, {"path": "/movies-4k", "freeSpace": 90}]),
        ),
        ("GET", "/api/v3/tag") => corps(json!([{"id": 2, "label": "vf"}])),
        ("POST", "/api/v3/movie") if m.radarr_ajouts_refuses => (400, b"refus".to_vec()),
        ("POST", "/api/v3/movie") => (201, b"{}".to_vec()),
        ("GET", p) if p.starts_with("/api/v3/movie/") => match m
            .films
            .iter()
            .find(|f| format!("/api/v3/movie/{}", f["id"]) == p)
        {
            Some(f) => corps(f.clone()),
            None => (404, vec![]),
        },
        ("GET", "/api/v3/release") => corps(json!([
            {"guid": "g-rejetee", "indexerId": 4, "title": "Film.A.2160p", "approved": false, "rejections": ["Hors profil"], "customFormatScore": 90},
            {"guid": "g-acceptee", "indexerId": 4, "title": "Film.A.1080p", "approved": true, "seeders": 12, "size": 4000,
             "quality": {"quality": {"name": "Bluray-1080p"}}}])),
        ("GET", "/api/v3/queue") => corps(json!({"records": [
            {"id": 55, "movieId": RADARR_ID + 101, "title": "Film.A.1080p", "size": 100.0, "sizeleft": 25.0, "status": "downloading",
             "downloadId": "HASH", "movie": {"id": RADARR_ID + 101, "tmdbId": 101, "title": "Film A", "year": 2020}}]})),
        ("GET", "/api/v3/wanted/missing") => corps(json!({"totalRecords": 4, "records": [
            {"id": RADARR_ID + 103, "tmdbId": 103, "title": "Film C", "year": 2022, "qualityProfileId": 7}]})),
        ("GET", "/api/v3/history") | ("GET", "/api/v3/blocklist") => corps(json!({"records": []})),
        ("PUT", _) | ("DELETE", _) | ("POST", "/api/v3/command" | "/api/v3/release") => {
            (200, b"{}".to_vec())
        }
        _ => (404, vec![]),
    }
}

fn reponse_sonarr(r: &Requete, m: &Mutex<Monde>) -> (u16, Vec<u8>) {
    let m = m.lock().unwrap();
    if m.sonarr_en_panne {
        return (500, vec![]);
    }
    let corps = |v: Value| (200, v.to_string().into_bytes());
    if let Some(id) = r.query.strip_prefix("seriesId=") {
        if m.series_en_panne.iter().any(|s| s.to_string() == id) {
            return (500, vec![]);
        }
        if id != SONARR_ID.to_string() {
            return corps(json!([]));
        }
    }
    let fichier =
        |s: i64, e: i64| s * 100 + e - i64::from(m.dans_le_fichier_precedent.contains(&(s, e)));
    let serie = json!({"id": SONARR_ID, "tmdbId": 201, "tvdbId": 3201, "title": "La Serie", "year": 2019,
        "seasons": [{"seasonNumber": 1, "monitored": true}, {"seasonNumber": 2, "monitored": false}]});
    match (r.methode.as_str(), r.chemin.as_str()) {
        ("GET", "/api/v3/series") => {
            let mut series = m.autres_series.clone();
            series.push(serie);
            corps(json!(series))
        }
        ("GET", p) if p == format!("/api/v3/series/{SONARR_ID}") => corps(serie),
        ("PUT", _) | ("POST", "/api/v3/command") => (200, b"{}".to_vec()),
        ("GET", "/api/v3/episode") => corps(json!(m
            .episodes
            .iter()
            .map(|(s, e, f)| json!({"seasonNumber": s, "episodeNumber": e, "hasFile": f, "episodeFileId": fichier(*s, *e), "title": format!("Ep {e}")}))
            .collect::<Vec<_>>())),
        ("GET", "/api/v3/episodefile") => corps(json!(m
            .episodes
            .iter()
            .filter(|(s, e, f)| *f && fichier(*s, *e) == s * 100 + e)
            .map(|(s, e, _)| json!({"id": s * 100 + e, "path": format!("/tv/La Serie/S0{s}E0{e}.mkv"), "size": 10}))
            .collect::<Vec<_>>())),
        _ => (404, vec![]),
    }
}

async fn env_avec(regler: impl FnOnce(&mut Config)) -> Option<Env> {
    if !ffmpeg_present() {
        eprintln!("ignoré : ffmpeg absent");
        return None;
    }
    let medias = medias();
    let (base, url) = postgres().await?;
    let monde = Arc::new(Mutex::new(Monde {
        films: vec![
            film_radarr(101, "Film A", Some("/movies/Film A (2020)/Film.A.mp4")),
            film_radarr(102, "Film B", Some("/movies/Film B/Film.B.exe.mkv")),
        ],
        episodes: vec![(1, 1, true), (1, 2, true), (2, 1, false)],
        ..Monde::default()
    }));
    let droits: Arc<Mutex<HashMap<String, Vec<&'static str>>>> =
        Arc::new(Mutex::new(HashMap::from([
            ("sub-alice".to_string(), vec!["access", "request"]),
            ("sub-bob".to_string(), vec!["access", "request"]),
            ("sub-carole".to_string(), vec!["access"]),
            ("sub-admin".to_string(), vec!["access", "request", "admin"]),
            ("sub-dora".to_string(), vec!["access", "download"]),
        ])));
    let gateway = faux_avec_entetes(|r| {
        let qui = r
            .entete("authorization")
            .strip_prefix("Bearer ")
            .unwrap_or_default()
            .to_string();
        let qui = if qui.is_empty() {
            r.entete("cookie")
                .split("plbls_sid=")
                .nth(1)
                .unwrap_or_default()
                .to_string()
        } else {
            qui
        };
        if qui.is_empty() || qui == "invalide" {
            return (401, vec![], vec![]);
        }
        (
            200,
            vec![],
            json!({"id": format!("sub-{qui}"), "name": qui, "email": format!("{qui}@x.fr")})
                .to_string()
                .into_bytes(),
        )
    })
    .await;
    let d = droits.clone();
    let aegis_en_panne = Arc::new(AtomicBool::new(false));
    let p = aegis_en_panne.clone();
    let aegis = faux_avec_entetes(move |r| {
        if p.load(Ordering::SeqCst) {
            return (503, vec![], vec![]);
        }
        if r.chemin == "/v1/manifest" {
            return (200, vec![], b"{}".to_vec());
        }
        if r.chemin == "/v1/check/batch" {
            let d = d.lock().unwrap();
            if d.contains_key("panne") {
                return (503, vec![], vec![]);
            }
            let demande = r.json();
            let permission = demande["permission"].as_str().unwrap_or_default();
            let permis: Vec<&Value> = demande["subs"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|s| {
                    d.get(s.as_str().unwrap())
                        .is_some_and(|l| l.iter().any(|p| format!("entracte:{p}") == permission))
                })
                .collect();
            return (
                200,
                vec![],
                json!({ "allowed": permis }).to_string().into_bytes(),
            );
        }
        let sub = r.json()["sub"].as_str().unwrap_or_default().to_string();
        let perms: serde_json::Map<String, Value> = d
            .lock()
            .unwrap()
            .get(&sub)
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|p| (format!("entracte:{p}"), json!({"allow": ["*"], "deny": []})))
            .collect();
        (
            200,
            vec![],
            json!({"sub": sub, "permissions": perms})
                .to_string()
                .into_bytes(),
        )
    })
    .await;
    let panne = Arc::new(AtomicBool::new(false));
    let p = panne.clone();
    let tmdb = faux_avec_entetes(move |r| reponse_tmdb(r, &p)).await;
    let m = monde.clone();
    let radarr = faux_avec_entetes(move |r| {
        let (s, c) = reponse_radarr(r, &m);
        (s, vec![], c)
    })
    .await;
    let m = monde.clone();
    let sonarr = faux_avec_entetes(move |r| {
        let (s, c) = reponse_sonarr(r, &m);
        (s, vec![], c)
    })
    .await;
    let transcodage = tempfile::tempdir().unwrap();
    let mut cfg = Config::pour_tests(&url);
    cfg.gateway_url = gateway.url.clone();
    cfg.aegis = Some((aegis.url.clone(), "jeton-aegis".into()));
    cfg.jeton_taniere = "jeton-taniere".into();
    cfg.origines = vec!["https://estompe.plbls.fr".into()];
    cfg.radarr = Some(Arr {
        url: radarr.url.clone(),
        cle: "cle-radarr".into(),
        profil: None,
        racine: None,
    });
    cfg.sonarr = Some(Arr {
        url: sonarr.url.clone(),
        cle: "cle-sonarr".into(),
        profil: Some(3),
        racine: Some("/tv".into()),
    });
    cfg.tmdb_cle = "cle-tmdb".into();
    cfg.tmdb_url = tmdb.url.clone();
    cfg.tmdb_images = tmdb.url.clone();
    cfg.tvmaze_url = tmdb.url.clone();
    cfg.chemins = correspondances(&format!(
        "/movies={},/tv={}",
        medias.join("films").display(),
        medias.join("series").display()
    ))
    .unwrap();
    cfg.medias = medias.to_path_buf();
    cfg.dossier_transcodage = transcodage.path().join("t");
    cfg.jeton_service = "jeton-service-estompe".into();
    cfg.jeton_webhook = "jeton-webhook".into();
    regler(&mut cfg);
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&url)
        .await
        .unwrap();
    crate::MIGRATIONS.run(&pool).await.unwrap();
    let state = AppState::new(cfg, pool);
    state.transcodeur().preparer().await;
    Some(Env {
        _base: base,
        app: routes::routeur(state.clone()),
        state,
        monde,
        droits,
        tmdb_en_panne: panne,
        aegis_en_panne,
        radarr,
        sonarr,
        tmdb,
        _gateway: gateway,
        _aegis: aegis,
        _transcodage: transcodage,
    })
}

async fn env() -> Option<Env> {
    env_avec(|_| {}).await
}

struct Rep {
    statut: StatusCode,
    entetes: HeaderMap,
    corps: Vec<u8>,
}

impl Rep {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.corps).unwrap_or(Value::Null)
    }

    fn texte(&self) -> String {
        String::from_utf8_lossy(&self.corps).into_owned()
    }
}

async fn requete(app: &Router, req: Request<Body>) -> Rep {
    let r = app.clone().oneshot(req).await.unwrap();
    let statut = r.status();
    let entetes = r.headers().clone();
    let corps = to_bytes(r.into_body(), usize::MAX).await.unwrap().to_vec();
    Rep {
        statut,
        entetes,
        corps,
    }
}

async fn appel(
    e: &Env,
    qui: Option<&str>,
    methode: &str,
    chemin: &str,
    corps: Option<Value>,
) -> Rep {
    appel_avec(e, qui, methode, chemin, corps, &[]).await
}

async fn appel_avec(
    e: &Env,
    qui: Option<&str>,
    methode: &str,
    chemin: &str,
    corps: Option<Value>,
    entetes: &[(&str, &str)],
) -> Rep {
    let mut b = Request::builder().method(methode).uri(chemin);
    match qui {
        Some("admin") if chemin.starts_with("/admin/") => {
            b = b
                .header("authorization", "Bearer jeton-taniere")
                .header(commun::taniere::SUB, "sub-admin");
        }
        Some(q) => b = b.header("authorization", format!("Bearer {q}")),
        None => {}
    }
    for (k, v) in entetes {
        b = b.header(*k, *v);
    }
    let corps = match corps {
        Some(v) => {
            b = b.header("content-type", "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    requete(&e.app, b.body(corps).unwrap()).await
}

async fn get(e: &Env, qui: &str, chemin: &str) -> Rep {
    appel(e, Some(qui), "GET", chemin, None).await
}

async fn synchro(e: &Env) {
    crate::catalogue::synchroniser(&e.state).await;
}

fn sans_fuite(e: &Env, texte: &str, contexte: &str) {
    let medias = medias().to_string_lossy().to_string();
    for interdit in [
        medias.as_str(),
        "/movies/",
        "/tv/",
        &RADARR_ID.to_string(),
        &(RADARR_ID + 101).to_string(),
        &SONARR_ID.to_string(),
        "3201",
        e.tmdb.url.as_str(),
        "image.tmdb.org",
        "themoviedb",
        e.radarr.url.as_str(),
        e.sonarr.url.as_str(),
        "cle-tmdb",
    ] {
        assert!(
            !contient(texte, interdit),
            "{contexte} : « {interdit} » dans {texte}"
        );
    }
}

fn contient(texte: &str, interdit: &str) -> bool {
    if !interdit.bytes().all(|o| o.is_ascii_digit()) {
        return texte.contains(interdit);
    }
    texte.match_indices(interdit).any(|(i, _)| {
        let avant = texte[..i].chars().next_back();
        let apres = texte[i + interdit.len()..].chars().next();
        !avant.is_some_and(|c| c.is_ascii_alphanumeric())
            && !apres.is_some_and(|c| c.is_ascii_alphanumeric())
    })
}

#[test]
fn un_identifiant_numerique_ne_se_cherche_pas_dans_un_uuid() {
    assert!(!contient(
        r#"{"id":"c94f3a48-91ea-4cc1-ba34-b3e8f003201c"}"#,
        "3201"
    ));
    assert!(contient(r#"{"tvdb_id":3201}"#, "3201"));
    assert!(contient("/series/3201/poster", "3201"));
    assert!(contient("3201", "3201"));
    assert!(contient("/movies/x", "/movies/"));
}

async fn id_de(e: &Env, titre: &str) -> String {
    let l = get(e, "alice", "/library?limit=100").await.json();
    l["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["title"] == titre)
        .unwrap_or_else(|| panic!("{titre} absent de {l}"))["id"]
        .as_str()
        .unwrap()
        .to_string()
}

async fn attendre(mut condition: impl FnMut() -> bool, quoi: &str) {
    let limite = Instant::now() + Duration::from_secs(20);
    while !condition() {
        assert!(Instant::now() < limite, "délai dépassé : {quoi}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn exemple(chemin: &str) -> String {
    let id = "00000000-0000-0000-0000-000000000001";
    chemin
        .replace("{id}", id)
        .replace("{n}", "1")
        .replace("{tmdb_id}", "201")
        .replace("{nom}", "a.jpg")
        .replace("{service}", "radarr")
        .replace("{jeton}", "x.1.y")
        .replace("{segment}", "seg00000.ts")
}

#[tokio::test]
async fn connexion_annonce_les_comptes_sans_session() {
    let Some(e) = env().await else { return };
    let r = appel(&e, None, "GET", "/connexion", None).await;
    assert_eq!(r.statut, StatusCode::OK);
    assert_eq!(
        r.json(),
        json!({ "issuer": "https://auth.exemple.fr/realms/x" })
    );
}

#[tokio::test]
async fn chaque_route_protegee_refuse_sans_session_et_sans_permission() {
    let Some(e) = env().await else { return };
    e.droits
        .lock()
        .unwrap()
        .insert("sub-personne".into(), vec![]);
    for (route, _) in routes::table() {
        let chemin = exemple(route.chemin);
        let m = route.methode.as_str();
        let corps = (m != "GET" && m != "DELETE").then(|| json!({}));
        match route.garde {
            Garde::Droit(d) => {
                let r = appel(&e, None, m, &chemin, corps.clone()).await;
                assert_eq!(
                    r.statut,
                    StatusCode::UNAUTHORIZED,
                    "{m} {chemin} sans session"
                );
                let r = appel(&e, Some("personne"), m, &chemin, corps.clone()).await;
                assert_eq!(
                    r.statut,
                    StatusCode::FORBIDDEN,
                    "{m} {chemin} sans permission"
                );
                assert!(r.texte().contains(&d.nom()), "{m} {chemin} : {}", r.texte());
                let sous = match d {
                    Droit::Acces => None,
                    Droit::Demande => Some("carole"),
                    Droit::Admin => None,
                    Droit::Telechargement => Some("carole"),
                };
                if let Some(q) = sous {
                    let r = appel(&e, Some(q), m, &chemin, corps.clone()).await;
                    assert_eq!(r.statut, StatusCode::FORBIDDEN, "{m} {chemin} pour {q}");
                }
            }
            Garde::Taniere => {
                for (qui, entetes) in [
                    (None, vec![]),
                    (Some("alice"), vec![]),
                    (Some("admin"), vec![("x-forwarded-for", "1.2.3.4")]),
                ] {
                    let r = appel_avec(&e, qui, m, &chemin, corps.clone(), &entetes).await;
                    assert_eq!(
                        r.statut,
                        StatusCode::UNAUTHORIZED,
                        "{m} {chemin} pour {qui:?}"
                    );
                }
            }
            Garde::Session(_) => {
                assert_eq!(
                    appel(&e, None, m, &chemin, None).await.statut,
                    StatusCode::UNAUTHORIZED
                );
                let r = appel(&e, Some("personne"), m, &chemin, None).await;
                assert_eq!(r.statut, StatusCode::OK);
                assert_eq!(
                    r.json()["permissions"],
                    json!({"access": false, "request": false, "admin": false, "download": false})
                );
            }
            Garde::Service(_) | Garde::Webhook(_) => {
                assert_eq!(
                    appel(&e, Some("admin"), m, &chemin, corps.clone())
                        .await
                        .statut,
                    StatusCode::UNAUTHORIZED,
                    "{m} {chemin}"
                );
            }
            Garde::Jeton(_) => {
                assert_eq!(
                    appel(&e, Some("admin"), m, &chemin, None).await.statut,
                    StatusCode::UNAUTHORIZED,
                    "{m} {chemin}"
                );
            }
            Garde::Public(_) => {
                assert!(
                    appel(&e, None, m, &chemin, None).await.statut.is_success(),
                    "{m} {chemin}"
                );
            }
        }
    }
    let r = get(&e, "invalide", "/library").await;
    assert_eq!(r.statut, StatusCode::UNAUTHORIZED);
    let r = appel(&e, Some("alice"), "GET", "/me", None).await.json();
    assert_eq!(
        r["permissions"],
        json!({"access": true, "request": true, "admin": false, "download": false})
    );
}

#[tokio::test]
async fn origine_et_cors() {
    let Some(e) = env().await else { return };
    let r = appel_avec(
        &e,
        None,
        "PUT",
        "/titles/x/progress",
        Some(json!({})),
        &[
            ("cookie", "__Secure-plbls_sid=alice"),
            ("origin", "https://ailleurs.fr"),
        ],
    )
    .await;
    assert_eq!(
        (r.statut, r.json()["error"].clone()),
        (StatusCode::FORBIDDEN, json!("bad_origin"))
    );
    let r = appel_avec(
        &e,
        None,
        "OPTIONS",
        "/library",
        None,
        &[("origin", "https://estompe.plbls.fr")],
    )
    .await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT);
    assert_eq!(
        r.entetes["access-control-allow-origin"],
        "https://estompe.plbls.fr"
    );
    let r = appel_avec(
        &e,
        None,
        "GET",
        "/library",
        None,
        &[
            ("cookie", "__Secure-plbls_sid=alice"),
            ("origin", "https://estompe.plbls.fr"),
        ],
    )
    .await;
    assert_eq!(r.statut, StatusCode::OK);
    assert_eq!(r.entetes["access-control-allow-credentials"], "true");
    let tele = [("origin", "https://www.gstatic.com")];
    let r = appel_avec(&e, None, "GET", "/stream/x/hls.m3u8", None, &tele).await;
    assert_eq!(r.statut, StatusCode::UNAUTHORIZED);
    assert_eq!(r.entetes["access-control-allow-origin"], "*");
    assert!(!r.entetes.contains_key("access-control-allow-credentials"));
    let r = appel_avec(&e, None, "OPTIONS", "/stream/x/direct", None, &tele).await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT);
    assert_eq!(r.entetes["access-control-allow-origin"], "*");
    assert_eq!(r.entetes["access-control-allow-headers"], "Range");
    let r = appel_avec(&e, Some("alice"), "GET", "/library", None, &tele).await;
    assert_eq!(r.statut, StatusCode::OK);
    assert!(!r.entetes.contains_key("access-control-allow-origin"));
    let r = appel_avec(&e, None, "DELETE", "/streams/x", None, &tele).await;
    assert!(!r.entetes.contains_key("access-control-allow-origin"));
}

#[tokio::test]
async fn catalogue_synchronise_filtre_et_garde_les_titres_absents() {
    let Some(e) = env().await else { return };
    synchro(&e).await;
    let l = get(&e, "alice", "/library").await;
    assert_eq!(l.statut, StatusCode::OK);
    let v = l.json();
    let titres_possedes: Vec<String> = v["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["title"].as_str().unwrap().to_string())
        .collect();
    assert!(
        titres_possedes.contains(&"Film A".to_string())
            && titres_possedes.contains(&"La Série".to_string()),
        "{v}"
    );
    assert!(!titres_possedes.contains(&"Film B".to_string()), "{v}");
    assert_eq!(v["total"], 2);
    sans_fuite(&e, &l.texte(), "/library");
    assert_eq!(
        get(&e, "alice", "/library?kind=movie").await.json()["total"],
        1
    );
    assert_eq!(
        get(&e, "alice", "/library?q=s%C3%A9rie").await.json()["total"],
        1
    );
    assert_eq!(
        get(&e, "alice", "/library?genre=Com%C3%A9die").await.json()["total"],
        0
    );
    assert_eq!(
        get(&e, "alice", "/library?year=2019-2019").await.json()["total"],
        1
    );
    assert_eq!(
        get(&e, "alice", "/library?sort=nope").await.statut,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        get(&e, "alice", "/genres").await.json()["genres"],
        json!(["Drame"])
    );
    let ecartes = get(&e, "admin", "/admin/rejected").await;
    assert_eq!(ecartes.json()["items"][0]["name"], "Film.B.exe.mkv");
    assert_eq!(ecartes.json()["items"][0]["reason"], "double_extension");
    sans_fuite(&e, &ecartes.texte(), "/admin/rejected");

    let film = id_de(&e, "Film A").await;
    let serie = id_de(&e, "La Série").await;
    let d = get(&e, "alice", &format!("/titles/{film}")).await;
    let dj = d.json();
    assert_eq!(dj["duration"].as_f64().map(|x| x.round()), Some(8.0));
    assert_eq!(dj["qualities"], json!(["original", "480p"]));
    assert_eq!(dj["subtitles"][0]["label"], "Français");
    sans_fuite(&e, &d.texte(), "/titles/{id}");
    let saisons = get(&e, "alice", &format!("/titles/{serie}/seasons")).await;
    let sj = saisons.json();
    assert_eq!(sj["items"].as_array().unwrap().len(), 2, "{sj}");
    assert_eq!(sj["items"][0]["available_count"], 2);
    assert_eq!(sj["items"][1]["available"], false);
    let ep = get(&e, "alice", &format!("/titles/{serie}/seasons/1/episodes")).await;
    assert_eq!(ep.json()["items"][0]["title"], "Pilote");
    assert_eq!(ep.json()["items"][1]["title"], "Suite");
    assert_eq!(ep.json()["items"][0]["series_title"], "La Série");
    sans_fuite(&e, &ep.texte(), "episodes");
    let image = get(&e, "alice", &format!("/titles/{film}/image")).await;
    assert_eq!(
        (image.statut, image.texte()),
        (StatusCode::OK, "IMG-a101.jpg".to_string())
    );

    e.monde.lock().unwrap().films[0] = film_radarr(101, "Film A", None);
    synchro(&e).await;
    assert_eq!(get(&e, "alice", "/library").await.json()["total"], 1);
    let absent = get(&e, "alice", &format!("/titles/{film}")).await.json();
    assert_eq!(
        (
            absent["title"].clone(),
            absent["available"].clone(),
            absent["poster"].clone()
        ),
        (json!("Film A"), json!(false), json!(true))
    );
    e.tmdb_en_panne.store(true, Ordering::SeqCst);
    let image = get(&e, "alice", &format!("/titles/{film}/image")).await;
    assert_eq!(
        image.statut,
        StatusCode::OK,
        "affiche servie depuis le cache"
    );

    e.monde.lock().unwrap().radarr_en_panne = true;
    synchro(&e).await;
    assert_eq!(get(&e, "alice", "/library").await.json()["total"], 1);
    let etat = get(&e, "admin", "/admin/status").await;
    let sync = etat.json()["sync"].clone();
    let radarr = sync
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["source"] == "radarr")
        .unwrap()
        .clone();
    assert!(radarr["error"].as_str().unwrap().contains("500"), "{sync}");
    assert!(radarr["succeeded_at"].is_string());
    sans_fuite(&e, &etat.texte(), "/admin/status");
}

#[tokio::test]
async fn medias_inaccessibles_rien_n_est_retire() {
    let Some(e) = env().await else { return };
    synchro(&e).await;
    assert_eq!(get(&e, "alice", "/library").await.json()["total"], 2);
    let mut cfg = e.state.config().clone();
    cfg.chemins =
        correspondances("/movies=/medias/absent/films,/tv=/medias/absent/series").unwrap();
    let demonte = AppState::new(cfg, e.state.pool().clone());
    crate::catalogue::synchroniser(&demonte).await;
    assert_eq!(get(&e, "alice", "/library").await.json()["total"], 2);
    let etat = get(&e, "admin", "/admin/status").await.json();
    for source in ["radarr", "sonarr"] {
        let s = etat["sync"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["source"] == source)
            .unwrap()
            .clone();
        assert!(
            s["error"].as_str().unwrap().contains("inaccessible"),
            "{source} : {etat}"
        );
    }
    assert!(
        get(&e, "admin", "/admin/rejected").await.json()["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|f| f["reason"] != "fichier_inaccessible")
    );
}

#[tokio::test]
async fn synchronisation_demandee_pendant_une_autre_relancee() {
    let Some(e) = env().await else { return };
    let verrou = e.state.verrou_synchro().lock().await;
    crate::catalogue::synchroniser(&e.state).await;
    assert_eq!(get(&e, "alice", "/library").await.json()["total"], 0);
    assert!(e.state.synchro_relancee(), "la demande est retenue");
    drop(verrou);
}

async fn ouvrir(e: &Env, qui: &str, id: &str, corps: Value) -> Rep {
    appel(
        e,
        Some(qui),
        "POST",
        &format!("/titles/{id}/playback"),
        Some(corps),
    )
    .await
}

fn navigateur() -> Value {
    json!({"containers": ["mp4", "webm"], "video": ["h264", "vp9"], "audio": ["aac", "opus"]})
}

#[tokio::test]
async fn lecture_directe_hls_jetons_et_limites() {
    let Some(e) = env_avec(|c| {
        c.max_transcodages = 1;
        c.inactivite = Duration::from_secs(1);
    })
    .await
    else {
        return;
    };
    e.monde.lock().unwrap().films.push(film_radarr(
        103,
        "Film C",
        Some("/movies/Film C/Film.C.mkv"),
    ));
    synchro(&e).await;
    let a = id_de(&e, "Film A").await;
    let c = id_de(&e, "Film C").await;

    let r = ouvrir(&e, "alice", &a, json!({"support": navigateur()})).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let o = r.json();
    assert_eq!(o["mode"], "direct");
    sans_fuite(&e, &r.texte(), "playback");
    let url = o["url"].as_str().unwrap().to_string();
    let plage = appel_avec(&e, None, "GET", &url, None, &[("range", "bytes=0-99")]).await;
    assert_eq!(plage.statut, StatusCode::PARTIAL_CONTENT);
    assert_eq!(plage.corps.len(), 100);
    assert!(
        plage.entetes["content-range"]
            .to_str()
            .unwrap()
            .starts_with("bytes 0-99/")
    );
    let tout = appel(&e, None, "GET", &url, None).await;
    assert_eq!(
        (tout.statut, tout.entetes["content-type"].to_str().unwrap()),
        (StatusCode::OK, "video/mp4")
    );
    assert_eq!(
        appel_avec(
            &e,
            None,
            "GET",
            &url,
            None,
            &[("range", "bytes=999999999-")]
        )
        .await
        .statut,
        StatusCode::RANGE_NOT_SATISFIABLE
    );
    assert_eq!(
        appel(&e, Some("bob"), "GET", &url, None).await.statut,
        StatusCode::FORBIDDEN
    );
    let falsifie = format!("{}x", url.trim_end_matches("/direct"));
    assert_eq!(
        appel(&e, None, "GET", &format!("{falsifie}/direct"), None)
            .await
            .statut,
        StatusCode::UNAUTHORIZED
    );
    let st = get(&e, "alice", o["subtitles"][0]["url"].as_str().unwrap()).await;
    assert!(
        st.texte().starts_with("WEBVTT") && st.texte().contains("Externe"),
        "{}",
        st.texte()
    );

    let r = ouvrir(
        &e,
        "alice",
        &c,
        json!({"support": navigateur(), "audio": 1}),
    )
    .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let h = r.json();
    assert_eq!(h["mode"], "hls");
    assert_eq!(h["audio"].as_array().unwrap().len(), 2);
    let flux_a = h["stream_id"].as_str().unwrap().to_string();
    let playlist = appel(&e, None, "GET", h["url"].as_str().unwrap(), None).await;
    assert_eq!(playlist.statut, StatusCode::OK, "{}", playlist.texte());
    assert!(
        playlist.texte().contains("seg00000.ts"),
        "{}",
        playlist.texte()
    );
    sans_fuite(&e, &playlist.texte(), "playlist");
    assert!(
        !playlist.texte().contains(
            &e.state
                .config()
                .dossier_transcodage
                .to_string_lossy()
                .to_string()
        )
    );
    let base = h["url"]
        .as_str()
        .unwrap()
        .trim_end_matches("hls.m3u8")
        .to_string();
    let seg = appel(&e, None, "GET", &format!("{base}seg00000.ts"), None).await;
    assert_eq!(
        (seg.statut, seg.entetes["content-type"].to_str().unwrap()),
        (StatusCode::OK, "video/mp2t")
    );
    assert!(seg.corps.len() > 1000);
    assert_eq!(
        appel(&e, None, "GET", &format!("{base}..%2Fx"), None)
            .await
            .statut,
        StatusCode::NOT_FOUND
    );
    let st = appel(
        &e,
        None,
        "GET",
        h["subtitles"][0]["url"].as_str().unwrap(),
        None,
    )
    .await;
    assert!(
        st.texte().contains("Bonjour") && !st.texte().contains("script"),
        "{}",
        st.texte()
    );

    let pid = e.state.transcodeur().pid(&flux_a).unwrap();
    assert_eq!(
        appel(
            &e,
            Some("bob"),
            "DELETE",
            &format!("/streams/{flux_a}"),
            None
        )
        .await
        .statut,
        StatusCode::NOT_FOUND
    );
    let dossier = e.state.transcodeur().dossier(&flux_a).unwrap();
    assert_eq!(
        appel(
            &e,
            Some("alice"),
            "DELETE",
            &format!("/streams/{flux_a}"),
            None
        )
        .await
        .statut,
        StatusCode::NO_CONTENT
    );
    attendre(
        || {
            !Path::new(&format!("/proc/{pid}")).exists()
                || std::fs::read_to_string(format!("/proc/{pid}/stat"))
                    .is_ok_and(|s| s.contains(") Z "))
        },
        "ffmpeg arrêté",
    )
    .await;
    assert!(!dossier.exists());
    assert_eq!(
        appel(&e, None, "GET", h["url"].as_str().unwrap(), None)
            .await
            .statut,
        StatusCode::UNAUTHORIZED
    );

    let r = ouvrir(&e, "bob", &c, json!({"quality": "original"})).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let flux_b = r.json()["stream_id"].as_str().unwrap().to_string();
    assert!(e.state.transcodeur().pid(&flux_b).is_some());
    let dossier_b = e.state.transcodeur().dossier(&flux_b).unwrap();
    let etat = e.state.clone();
    let limite = Instant::now() + Duration::from_secs(20);
    while etat.transcodeur().nombre() > 0 {
        assert!(
            Instant::now() < limite,
            "transcodage sans spectateur non arrêté"
        );
        crate::lecture::menage(&etat).await;
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(!dossier_b.exists());
    assert_eq!(
        appel(
            &e,
            Some("bob"),
            "DELETE",
            &format!("/streams/{flux_b}"),
            None
        )
        .await
        .statut,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn changer_de_palier_ou_de_piste_reprend_a_la_meme_position() {
    let Some(e) = env().await else { return };
    synchro(&e).await;
    let a = id_de(&e, "Film A").await;
    let r = ouvrir(
        &e,
        "alice",
        &a,
        json!({"support": navigateur(), "start": 2.5}),
    )
    .await
    .json();
    assert_eq!(
        (r["mode"].clone(), r["start"].clone(), r["offset"].clone()),
        (json!("direct"), json!(2.5), json!(0.0))
    );
    let ancien = r["url"].as_str().unwrap().to_string();
    let r2 = ouvrir(
        &e,
        "alice",
        &a,
        json!({"support": navigateur(), "start": 6.0, "quality": "480p"}),
    )
    .await;
    assert_eq!(r2.statut, StatusCode::OK, "{}", r2.texte());
    let r2 = r2.json();
    assert_eq!(
        (
            r2["mode"].clone(),
            r2["start"].clone(),
            r2["offset"].clone(),
            r2["quality"].clone(),
            r2["video"].clone()
        ),
        (
            json!("hls"),
            json!(6.0),
            json!(4.0),
            json!("480p"),
            json!({"codec": "h264", "copy": false})
        ),
        "un réencodage part du multiple de 4 s qui précède la position demandée"
    );
    assert_eq!(
        appel(&e, None, "GET", &ancien, None).await.statut,
        StatusCode::UNAUTHORIZED,
        "l'ancien flux est remplacé"
    );
    let playlist = appel(&e, None, "GET", r2["url"].as_str().unwrap(), None).await;
    assert_eq!(playlist.statut, StatusCode::OK);
    assert!(
        playlist.texte().contains("seg00001.ts") && !playlist.texte().contains("seg00000.ts"),
        "les segments d'un réencodage sont numérotés depuis le début du titre : {}",
        playlist.texte()
    );
    let p = e
        .state
        .transcodeur()
        .parametres(r2["stream_id"].as_str().unwrap())
        .unwrap();
    assert_eq!(
        (p.debut, p.origine, p.hauteur, p.copie_video),
        (4.0, 4.0, Some(480), false)
    );
    assert_eq!(
        e.state
            .transcodeur()
            .abonnement(r2["stream_id"].as_str().unwrap())
            .map(|a| (a.avance, a.premier)),
        Some((2.0, 1))
    );
    assert_eq!(
        ouvrir(&e, "alice", &a, json!({"quality": "1080p"}))
            .await
            .statut,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        ouvrir(&e, "alice", &a, json!({"audio": 4})).await.statut,
        StatusCode::BAD_REQUEST
    );
    sqlx::query("UPDATE fichiers SET infos = infos #- '{video,bits}' WHERE titre_id::text = $1")
        .bind(&a)
        .execute(e.state.pool())
        .await
        .unwrap();
    let r3 = ouvrir(
        &e,
        "alice",
        &a,
        json!({"support": {"containers": [], "video": ["h264"], "audio": []}, "start": 4.0}),
    )
    .await
    .json();
    let p = e
        .state
        .transcodeur()
        .parametres(r3["stream_id"].as_str().unwrap())
        .unwrap();
    assert_eq!(r3["video"], json!({"codec": "h264", "copy": true}));
    let bits: Option<i32> = sqlx::query_scalar(
        "SELECT (infos #>> '{video,bits}')::int FROM fichiers WHERE titre_id::text = $1",
    )
    .bind(&a)
    .fetch_one(e.state.pool())
    .await
    .unwrap();
    assert_eq!(bits, Some(8), "la profondeur manquante est relue en H.264");
    assert_ne!(r2["cache"], r3["cache"]);
    assert_eq!(
        (r3["mode"].clone(), p.copie_video, p.debut),
        (json!("hls"), true, 0.0),
        "une copie de la vidéo part de l'image clé qui précède la position demandée"
    );
    assert_eq!(
        (r3["start"].clone(), r3["offset"].clone()),
        (json!(4.0), json!(0.0))
    );
    assert!(
        e.state
            .transcodeur()
            .pid(r2["stream_id"].as_str().unwrap())
            .is_none()
    );
}

async fn films_longs<const N: usize>(e: &Env, noms: [&str; N]) -> [String; N] {
    static SOURCE: OnceLock<std::path::PathBuf> = OnceLock::new();
    let source = SOURCE.get_or_init(|| {
        let dest = medias().join("films/source-longue.mkv");
        generer(
            &dest,
            &[
                "-f",
                "lavfi",
                "-i",
                "testsrc=size=1280x720:rate=5:duration=300",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=300",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-g",
                "10",
                "-c:a",
                "aac",
            ],
        );
        dest
    });
    for (n, nom) in noms.iter().enumerate() {
        let chemin = format!("films/{nom}/{nom}.mkv");
        let dest = medias().join(&chemin);
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        let _ = std::fs::hard_link(source, &dest);
        e.monde.lock().unwrap().films.push(film_radarr(
            300 + n as i64,
            nom,
            Some(&chemin.replacen("films", "/movies", 1)),
        ));
    }
    synchro(e).await;
    let mut ids = noms.map(String::from);
    for id in &mut ids {
        *id = id_de(e, id).await;
    }
    ids
}

fn recopie() -> Value {
    json!({"support": {"containers": [], "video": ["h264"], "audio": []}})
}

#[tokio::test]
async fn trois_recopies_demarrent_avec_une_limite_de_deux_reencodages() {
    let Some(e) = env_avec(|c| c.max_transcodages = 2).await else {
        return;
    };
    let ids = films_longs(&e, ["Long 1", "Long 2", "Long 3"]).await;
    let mut lectures = Vec::new();
    for (qui, id) in ["alice", "bob", "carole"].into_iter().zip(&ids) {
        let r = ouvrir(&e, qui, id, recopie()).await;
        assert_eq!(r.statut, StatusCode::OK, "{qui} : {}", r.texte());
        let r = r.json();
        assert_eq!(r["video"], json!({"codec": "h264", "copy": true}));
        lectures.push(r["url"].as_str().unwrap().to_string());
    }
    assert_eq!(e.state.transcodeur().nombre(), 3);
    for url in lectures {
        let playlist = appel(&e, None, "GET", &url, None).await;
        assert_eq!(playlist.statut, StatusCode::OK, "{}", playlist.texte());
        assert!(
            playlist
                .texte()
                .starts_with("#EXTM3U\n#EXT-X-START:TIME-OFFSET=0.000,PRECISE=YES\n"),
            "la lecture part du début même si la suite est déjà recopiée : {}",
            playlist.texte()
        );
        let segment = url.replace("hls.m3u8", "seg00000.ts");
        assert_eq!(
            appel(&e, None, "GET", &segment, None).await.statut,
            StatusCode::OK
        );
    }
}

#[tokio::test]
async fn reencodages_en_cours_refuses_au_dela_de_la_limite() {
    let Some(e) = env_avec(|c| {
        c.max_transcodages = 2;
        c.transcodage_vitesse = 1.0;
    })
    .await
    else {
        return;
    };
    let ids = films_longs(&e, ["Long 1", "Long 2", "Long 3"]).await;
    let petit = json!({"quality": "480p"});
    let mut flux = String::new();
    for (qui, id) in ["alice", "bob"].into_iter().zip(&ids) {
        let r = ouvrir(&e, qui, id, petit.clone()).await;
        assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
        flux = r.json()["stream_id"].as_str().unwrap().to_string();
    }
    let charge = ouvrir(&e, "carole", &ids[2], petit.clone()).await;
    assert_eq!(
        (charge.statut, charge.json()["error"].clone()),
        (StatusCode::SERVICE_UNAVAILABLE, json!("serveur_charge"))
    );
    assert!(
        charge.json()["message"]
            .as_str()
            .unwrap()
            .contains("convertit déjà trop de films")
    );
    let copie = ouvrir(&e, "carole", &ids[2], recopie()).await;
    assert_eq!(copie.statut, StatusCode::OK, "{}", copie.texte());
    e.state.transcodeur().arreter(&flux).await;
    let r = ouvrir(&e, "carole", &ids[2], petit).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
}

#[tokio::test]
async fn aegis_en_panne_les_flux_en_cours_continuent_dix_minutes() {
    let Some(e) = env().await else { return };
    synchro(&e).await;
    let a = id_de(&e, "Film A").await;
    let r = ouvrir(&e, "alice", &a, json!({"support": navigateur()})).await;
    let url = r.json()["url"].as_str().unwrap().to_string();
    let flux = || async { appel(&e, None, "GET", &url, None).await };
    assert_eq!(flux().await.statut, StatusCode::OK);

    let aegis = e.state.aegis().unwrap();
    e.aegis_en_panne.store(true, Ordering::SeqCst);
    aegis.vieillir(Duration::from_secs(60));
    assert_eq!(flux().await.statut, StatusCode::OK);
    let autre = get(&e, "alice", "/library").await;
    assert_eq!(
        (autre.statut, autre.json()["error"].clone()),
        (StatusCode::SERVICE_UNAVAILABLE, json!("aegis_unavailable")),
        "les autres routes restent fermées"
    );
    aegis.vieillir(Duration::from_secs(600));
    let r = flux().await;
    assert_eq!(
        (r.statut, r.json()["error"].clone()),
        (StatusCode::SERVICE_UNAVAILABLE, json!("aegis_unavailable"))
    );

    e.aegis_en_panne.store(false, Ordering::SeqCst);
    assert_eq!(flux().await.statut, StatusCode::OK);
    e.droits.lock().unwrap().remove("sub-alice");
    aegis.vieillir(Duration::from_secs(60));
    assert_eq!(flux().await.statut, StatusCode::FORBIDDEN);
    e.aegis_en_panne.store(true, Ordering::SeqCst);
    aegis.vieillir(Duration::from_secs(60));
    assert_eq!(
        flux().await.statut,
        StatusCode::FORBIDDEN,
        "un refus connu reste un refus pendant la panne"
    );
}

#[tokio::test]
async fn un_transcodage_partage_entre_les_spectateurs_d_un_titre() {
    let Some(e) = env_avec(|c| {
        c.max_transcodages = 1;
        c.transcodage_vitesse = 1.0;
    })
    .await
    else {
        return;
    };
    let [a] = films_longs(&e, ["Long 1"]).await;
    let demande = |debut: f64| json!({"quality": "480p", "start": debut});
    let alice = ouvrir(&e, "alice", &a, demande(0.0)).await;
    assert_eq!(alice.statut, StatusCode::OK, "{}", alice.texte());
    let alice = alice.json();
    let bob = ouvrir(&e, "bob", &a, demande(1.5)).await;
    assert_eq!(bob.statut, StatusCode::OK, "{}", bob.texte());
    let bob = bob.json();
    let (flux_a, flux_b) = (
        alice["stream_id"].as_str().unwrap().to_string(),
        bob["stream_id"].as_str().unwrap().to_string(),
    );
    let t = e.state.transcodeur();
    assert_ne!(flux_a, flux_b);
    assert_eq!((t.nombre(), t.lecteurs(&flux_b)), (1, 2));
    assert_eq!(t.dossier(&flux_a), t.dossier(&flux_b));
    assert_eq!(
        (bob["start"].clone(), bob["offset"].clone()),
        (json!(1.5), json!(0.0))
    );
    assert_eq!(alice["cache"], bob["cache"]);
    assert!(alice["cache"].as_str().unwrap().ends_with("-480p-0-g2"));
    assert_ne!(alice["url"], bob["url"]);

    let autre = ouvrir(&e, "admin", &a, json!({"quality": "original"})).await;
    assert_eq!(
        (autre.statut, autre.json()["error"].clone()),
        (StatusCode::SERVICE_UNAVAILABLE, json!("serveur_charge")),
        "une autre qualité demande un transcodage de plus"
    );
    e.droits.lock().unwrap().remove("sub-carole");
    assert_eq!(
        ouvrir(&e, "carole", &a, demande(0.0)).await.statut,
        StatusCode::FORBIDDEN
    );
    assert_eq!((t.nombre(), t.lecteurs(&flux_a)), (1, 2));

    let dossier = t.dossier(&flux_a).unwrap();
    assert_eq!(
        appel(
            &e,
            Some("alice"),
            "DELETE",
            &format!("/streams/{flux_a}"),
            None
        )
        .await
        .statut,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        (t.nombre(), t.lecteurs(&flux_b), t.dossier(&flux_b)),
        (1, 1, Some(dossier.clone()))
    );
    assert_eq!(
        appel(&e, None, "GET", alice["url"].as_str().unwrap(), None)
            .await
            .statut,
        StatusCode::UNAUTHORIZED
    );
    let playlist = appel(&e, None, "GET", bob["url"].as_str().unwrap(), None).await;
    assert_eq!(playlist.statut, StatusCode::OK, "{}", playlist.texte());
    assert!(playlist.texte().contains("seg00000.ts"));
    let reprise = ouvrir(&e, "bob", &a, demande(2.0)).await.json();
    let flux_b2 = reprise["stream_id"].as_str().unwrap().to_string();
    assert_ne!(flux_b2, flux_b);
    assert_eq!(
        (t.nombre(), t.dossier(&flux_b2), t.lecteurs(&flux_b2)),
        (1, Some(dossier.clone()), 1),
        "rouvrir sa lecture garde le transcodage en cours"
    );
    assert_eq!(
        appel(
            &e,
            Some("bob"),
            "DELETE",
            &format!("/streams/{flux_b2}"),
            None
        )
        .await
        .statut,
        StatusCode::NO_CONTENT
    );
    assert_eq!(t.nombre(), 0);
    assert!(!dossier.exists());
}

fn ffmpeg_d_un_segment(dossier: &Path) -> String {
    use std::os::unix::fs::PermissionsExt;
    let chemin = dossier.join("ffmpeg-un-segment");
    std::fs::write(
        &chemin,
        "#!/bin/sh\nn=0\nprecedent=\nfor a in \"$@\"; do\n  [ \"$precedent\" = \"-start_number\" ] && n=$a\n  precedent=$a\ndone\nprintf x > \"$(dirname \"$precedent\")/$(printf 'seg%05d.ts' \"$n\")\"\nexec sleep 60\n",
    )
    .unwrap();
    std::fs::set_permissions(&chemin, std::fs::Permissions::from_mode(0o755)).unwrap();
    chemin.to_string_lossy().to_string()
}

#[tokio::test]
async fn segment_hors_du_transcodage_en_cours_le_deplace() {
    let outils = tempfile::tempdir().unwrap();
    let faux = ffmpeg_d_un_segment(outils.path());
    let Some(e) = env_avec(|c| {
        c.ffmpeg = faux;
        c.max_transcodages = 2;
    })
    .await
    else {
        return;
    };
    synchro(&e).await;
    let a = id_de(&e, "Film A").await;
    let t = e.state.transcodeur();
    let ouvre = |qui: &'static str| {
        let (e, a) = (&e, &a);
        async move {
            let r = ouvrir(e, qui, a, json!({"quality": "480p"})).await;
            assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
            let r = r.json();
            (
                r["stream_id"].as_str().unwrap().to_string(),
                r["url"]
                    .as_str()
                    .unwrap()
                    .trim_end_matches("hls.m3u8")
                    .to_string(),
            )
        }
    };
    let segment = |base: &str, nom: &str| {
        let (e, chemin) = (&e, format!("{base}{nom}"));
        async move { appel(e, None, "GET", &chemin, None).await.statut }
    };
    let (alice, base_alice) = ouvre("alice").await;
    let (bob, base_bob) = ouvre("bob").await;
    assert_eq!((t.nombre(), t.lecteurs(&alice)), (1, 2));
    let depart = t.rang(&alice);
    assert_eq!(segment(&base_alice, "seg00000.ts").await, StatusCode::OK);

    assert_eq!(
        segment(&base_alice, "seg00010.ts?avance=1").await,
        StatusCode::NOT_FOUND,
        "un préchargement ne déplace pas le transcodage"
    );
    assert_eq!((t.nombre(), t.rang(&alice)), (1, depart));

    assert_eq!(segment(&base_alice, "seg00010.ts").await, StatusCode::OK);
    assert_eq!(
        (t.nombre(), t.lecteurs(&alice), t.lecteurs(&bob)),
        (2, 1, 1),
        "la lecture hors du transcodage en cours en lance un à sa position"
    );
    let p = t.parametres(&alice).unwrap();
    assert_eq!((p.debut, p.origine, p.hauteur), (40.0, 40.0, Some(480)));
    assert_eq!(t.rang(&bob), depart);

    assert_eq!(segment(&base_bob, "seg00010.ts").await, StatusCode::OK);
    assert_eq!(
        (t.nombre(), t.lecteurs(&alice), t.rang(&bob)),
        (1, 2, t.rang(&alice)),
        "un segment déjà produit par un autre transcodage identique est partagé"
    );

    let (carole, base_carole) = ouvre("carole").await;
    assert_eq!((t.nombre(), t.lecteurs(&carole)), (2, 1));
    assert_eq!(segment(&base_carole, "seg00020.ts").await, StatusCode::OK);
    assert_eq!(
        (t.nombre(), t.parametres(&carole).unwrap().origine),
        (2, 80.0),
        "une personne seule sur son transcodage le déplace sans dépasser la limite"
    );
    let partage = t.rang(&alice);
    assert_eq!(
        segment(&base_alice, "seg00030.ts").await,
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(
        (t.nombre(), t.rang(&alice), t.lecteurs(&bob)),
        (2, partage, 2),
        "un déplacement refusé laisse le transcodage partagé en place"
    );
}

fn film_hevc(nom: &str, format: &str) -> bool {
    static PRETS: OnceLock<Mutex<HashMap<String, bool>>> = OnceLock::new();
    let mut prets = PRETS.get_or_init(Mutex::default).lock().unwrap();
    *prets.entry(nom.to_string()).or_insert_with(|| {
        let dest = medias().join(format!("films/{nom}/{nom}.mkv"));
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        Command::new("ffmpeg")
            .args(["-nostdin", "-hide_banner", "-loglevel", "error", "-y"])
            .args([
                "-f",
                "lavfi",
                "-i",
                "testsrc=size=320x180:rate=24:duration=8",
            ])
            .args(["-f", "lavfi", "-i", "sine=frequency=440:duration=8"])
            .args([
                "-c:v",
                "libx265",
                "-preset",
                "ultrafast",
                "-pix_fmt",
                format,
            ])
            .args(["-x265-params", "keyint=48:min-keyint=48:log-level=error"])
            .args(["-c:a", "ac3", "-shortest"])
            .arg(&dest)
            .status()
            .is_ok_and(|s| s.success())
    })
}

#[tokio::test]
async fn video_hevc_recopiee_selon_ce_que_l_appareil_decode() {
    let Some(e) = env().await else { return };
    if !film_hevc("Film H", "yuv420p") || !film_hevc("Film H10", "yuv420p10le") {
        eprintln!("ignoré : encodeur libx265 absent");
        return;
    }
    {
        let mut monde = e.monde.lock().unwrap();
        for (n, nom) in [(104, "Film H"), (105, "Film H10")] {
            monde.films.push(film_radarr(
                n,
                nom,
                Some(&format!("/movies/{nom}/{nom}.mkv")),
            ));
        }
    }
    synchro(&e).await;
    let h = id_de(&e, "Film H").await;
    let h10 = id_de(&e, "Film H10").await;
    let appareil = |video: &[&str]| json!({"support": {"containers": ["mp4"], "video": video, "audio": ["aac"]}});
    let t = e.state.transcodeur();

    let r = ouvrir(&e, "alice", &h, appareil(&["h264", "hevc"])).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let r = r.json();
    assert_eq!(
        (r["mode"].clone(), r["video"].clone()),
        (json!("hls"), json!({"codec": "hevc", "copy": true}))
    );
    let p = t.parametres(r["stream_id"].as_str().unwrap()).unwrap();
    assert!(p.copie_video && p.fmp4());
    let playlist = appel(&e, None, "GET", r["url"].as_str().unwrap(), None).await;
    assert_eq!(playlist.statut, StatusCode::OK, "{}", playlist.texte());
    assert!(
        playlist.texte().contains("#EXT-X-MAP:URI=\"init.mp4\"")
            && playlist.texte().contains("seg00000.m4s"),
        "{}",
        playlist.texte()
    );
    sans_fuite(&e, &playlist.texte(), "playlist fMP4");
    let base = r["url"].as_str().unwrap().trim_end_matches("hls.m3u8");
    for nom in ["init.mp4", "seg00000.m4s"] {
        let s = appel(&e, None, "GET", &format!("{base}{nom}"), None).await;
        assert_eq!(
            (s.statut, s.entetes["content-type"].to_str().unwrap()),
            (StatusCode::OK, "video/mp4"),
            "{nom}"
        );
        assert!(s.corps.len() > 100, "{nom}");
    }

    let r = ouvrir(&e, "alice", &h, appareil(&["h264"])).await.json();
    assert_eq!(r["video"], json!({"codec": "hevc", "copy": false}));
    let playlist = appel(&e, None, "GET", r["url"].as_str().unwrap(), None).await;
    assert!(
        playlist.texte().contains("seg00000.ts") && !playlist.texte().contains("EXT-X-MAP"),
        "{}",
        playlist.texte()
    );

    let r = ouvrir(&e, "alice", &h10, appareil(&["h264", "hevc"]))
        .await
        .json();
    assert_eq!(
        r["video"],
        json!({"codec": "hevc", "copy": false}),
        "une source 10 bits n'est recopiée que si l'appareil annonce ce profil"
    );
    let r = ouvrir(&e, "alice", &h10, appareil(&["h264", "hevc", "hevc10"]))
        .await
        .json();
    assert_eq!(r["video"], json!({"codec": "hevc", "copy": true}));
    let r = ouvrir(
        &e,
        "alice",
        &h10,
        json!({"support": {"video": ["hevc10"]}, "quality": "480p"}),
    )
    .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST, "{}", r.texte());

    sqlx::query(
        "UPDATE fichiers SET infos = infos #- '{video,bits}' WHERE chemin LIKE '%Film H.mkv'",
    )
    .execute(e.state.pool())
    .await
    .unwrap();
    let mut reprise = appareil(&["hevc"]);
    reprise["start"] = json!(5.5);
    let r = ouvrir(&e, "alice", &h, reprise).await.json();
    assert_eq!(r["video"], json!({"codec": "hevc", "copy": true}));
    let decalage = r["offset"].as_f64().unwrap();
    assert!(
        r["start"] == json!(5.5) && (4.0..4.1).contains(&decalage),
        "une recopie reprend sur l'image clé qui précède la position demandée : {r}"
    );
    let bits: Option<i32> = sqlx::query_scalar(
        "SELECT (infos #>> '{video,bits}')::int FROM fichiers WHERE chemin LIKE '%Film H.mkv'",
    )
    .fetch_one(e.state.pool())
    .await
    .unwrap();
    assert_eq!(
        bits,
        Some(8),
        "la profondeur de couleur manquante est relue puis gardée"
    );
}

#[tokio::test]
async fn plafond_disque_depasse_pendant_le_transcodage() {
    let Some(e) = env_avec(|c| c.transcodage_max_octets = 1).await else {
        return;
    };
    synchro(&e).await;
    let a = id_de(&e, "Film A").await;
    let r = ouvrir(&e, "alice", &a, json!({"quality": "480p"})).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let h = r.json();
    let flux = h["stream_id"].as_str().unwrap().to_string();
    let dossier = e.state.transcodeur().dossier(&flux).unwrap();
    attendre(
        || dossier.join("seg00000.ts").exists(),
        "premier segment écrit",
    )
    .await;
    assert!(e.state.transcodeur().taille().await > 1);
    crate::lecture::menage(&e.state).await;
    assert_eq!(e.state.transcodeur().nombre(), 0);
    assert!(!e.state.flux().existe(&flux));
    assert!(!dossier.exists());
    assert_eq!(
        appel(&e, None, "GET", h["url"].as_str().unwrap(), None)
            .await
            .statut,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn materiel_inutilisable_lecture_sur_le_cpu() {
    let Some(e) = env_avec(|c| {
        c.mode_materiel = ModeMateriel::Vaapi;
        c.peripherique = "/dev/absent-entracte".into();
    })
    .await
    else {
        return;
    };
    e.state.materiel().verifier(e.state.config()).await;
    let s = get(&e, "admin", "/admin/status").await.json();
    assert_eq!(
        (
            s["transcoding"]["requested"].clone(),
            s["transcoding"]["active"].clone()
        ),
        (json!("vaapi"), json!("cpu"))
    );
    assert!(
        s["transcoding"]["message"]
            .as_str()
            .unwrap()
            .contains("repli sur le CPU")
    );
    synchro(&e).await;
    let a = id_de(&e, "Film A").await;
    let r = ouvrir(&e, "alice", &a, json!({"quality": "480p"}))
        .await
        .json();
    assert_eq!(
        appel(&e, None, "GET", r["url"].as_str().unwrap(), None)
            .await
            .statut,
        StatusCode::OK
    );
}

#[tokio::test]
async fn progression_reprise_et_historique() {
    let Some(e) = env().await else { return };
    synchro(&e).await;
    let a = id_de(&e, "Film A").await;
    let serie = id_de(&e, "La Série").await;
    let episodes = get(&e, "alice", &format!("/titles/{serie}/seasons/1/episodes"))
        .await
        .json();
    let (e1, e2) = (
        episodes["items"][0]["id"].as_str().unwrap().to_string(),
        episodes["items"][1]["id"].as_str().unwrap().to_string(),
    );
    let progres = |qui: &'static str, id: String, p: f64, d: f64| {
        let e = &e;
        async move {
            appel(
                e,
                Some(qui),
                "PUT",
                &format!("/titles/{id}/progress"),
                Some(json!({"position": p, "duration": d})),
            )
            .await
            .statut
        }
    };
    assert_eq!(
        progres("alice", a.clone(), 10.0, 100.0).await,
        StatusCode::NO_CONTENT
    );
    let reprise = get(&e, "alice", "/continue").await.json();
    assert_eq!(reprise["items"][0]["id"], json!(a));
    assert_eq!(reprise["items"][0]["progress"]["position"], 10.0);
    assert!(
        get(&e, "alice", "/history").await.json()["items"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(
        get(&e, "bob", "/continue").await.json()["items"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        progres("bob", a.clone(), 50.0, 100.0).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        get(&e, "alice", "/continue").await.json()["items"][0]["progress"]["position"],
        10.0
    );

    assert_eq!(
        progres("alice", a.clone(), 95.0, 100.0).await,
        StatusCode::NO_CONTENT
    );
    assert!(
        get(&e, "alice", "/continue").await.json()["items"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let h = get(&e, "alice", "/history").await.json();
    assert_eq!(
        (h["total"].clone(), h["items"][0]["id"].clone()),
        (json!(1), json!(a))
    );
    let premier = h["items"][0]["seen_at"].as_str().unwrap().to_string();
    assert!(
        get(&e, "bob", "/history").await.json()["items"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    assert_eq!(
        progres("alice", e1.clone(), 39.0, 40.0).await,
        StatusCode::NO_CONTENT
    );
    let reprise = get(&e, "alice", "/continue").await.json();
    assert_eq!(
        reprise["items"][0]["id"],
        json!(e2),
        "épisode suivant : {reprise}"
    );
    let h = get(&e, "alice", "/history").await.json();
    assert_eq!(h["items"][0]["id"], json!(e1));
    assert_eq!(h["items"][0]["series_title"], "La Série");

    tokio::time::sleep(Duration::from_millis(5)).await;
    assert_eq!(
        progres("alice", a.clone(), 99.0, 100.0).await,
        StatusCode::NO_CONTENT
    );
    let h = get(&e, "alice", "/history").await.json();
    assert_eq!(h["total"], 2, "une entrée par titre");
    assert_eq!(h["items"][0]["id"], json!(a));
    assert_ne!(h["items"][0]["seen_at"].as_str().unwrap(), premier);

    for corps in [
        json!({"position": -1, "duration": 10}),
        json!({"position": 1, "duration": 0}),
        json!({"position": 1}),
        json!({"position": 90000, "duration": 10}),
    ] {
        let r = appel(
            &e,
            Some("alice"),
            "PUT",
            &format!("/titles/{a}/progress"),
            Some(corps.clone()),
        )
        .await;
        assert_eq!(r.statut, StatusCode::BAD_REQUEST, "{corps}");
    }
    assert_eq!(
        progres("alice", serie.clone(), 1.0, 10.0).await,
        StatusCode::NOT_FOUND
    );

    e.monde.lock().unwrap().films[0] = film_radarr(101, "Film A", None);
    synchro(&e).await;
    let h = get(&e, "alice", "/history").await;
    let hj = h.json();
    let film = hj["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == json!(a))
        .unwrap()
        .clone();
    assert_eq!(
        (
            film["title"].clone(),
            film["available"].clone(),
            film["poster"].clone()
        ),
        (json!("Film A"), json!(false), json!(true))
    );
    assert!(film["seen_at"].is_string());
    sans_fuite(&e, &h.texte(), "/history");
}

#[tokio::test]
async fn vu_a_la_main_sans_badge_ni_statistique() {
    let Some(e) = env().await else { return };
    synchro(&e).await;
    let film = id_de(&e, "Film A").await;
    let serie = id_de(&e, "La Série").await;
    sqlx::query("DELETE FROM titres WHERE serie_id = $1::uuid AND saison > 1")
        .bind(&serie)
        .execute(e.state.pool())
        .await
        .unwrap();
    for (saison, episode) in [(2, 1), (2, 2), (3, 1), (3, 2)] {
        sqlx::query(
            "INSERT INTO titres (genre, tmdb_id, serie_id, saison, episode, titre, duree, present)
             VALUES ('episode', 201, $1::uuid, $2, $3, 'x', 40, true)",
        )
        .bind(&serie)
        .bind(saison)
        .bind(episode)
        .execute(e.state.pool())
        .await
        .unwrap();
    }
    let ecrire = |qui: &'static str, methode: &'static str, chemin: String, corps: Value| {
        let e = &e;
        async move {
            appel(e, Some(qui), methode, &chemin, Some(corps))
                .await
                .statut
        }
    };
    let ids = |v: Value| -> Vec<String> {
        v["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["id"].as_str().unwrap().to_string())
            .collect()
    };
    let saison = |n: i32| {
        let e = &e;
        let serie = &serie;
        async move {
            get(e, "alice", &format!("/titles/{serie}/seasons/{n}/episodes"))
                .await
                .json()
        }
    };
    let vus = |v: Value| -> Vec<bool> {
        v["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["progress"]["seen"] == json!(true))
            .collect()
    };
    let (s2, s3) = (ids(saison(2).await), ids(saison(3).await));
    let ok = StatusCode::NO_CONTENT;

    for n in [1, 2] {
        assert_eq!(
            ecrire(
                "alice",
                "PUT",
                format!("/titles/{serie}/seasons/{n}/seen"),
                json!({"seen": true})
            )
            .await,
            ok
        );
    }
    assert_eq!(vus(saison(1).await), [true, true]);
    assert_eq!(vus(saison(2).await), [true, true]);
    assert_eq!(vus(saison(3).await), [false, false]);
    assert_eq!(
        ids(get(&e, "alice", "/continue").await.json()),
        [s3[0].clone()],
        "premier épisode non vu après deux saisons"
    );
    assert_eq!(
        get(&e, "alice", "/history").await.json(),
        json!({"items": [], "total": 0}),
        "l'historique ne liste que ce qui a été regardé"
    );
    assert!(ids(get(&e, "bob", "/continue").await.json()).is_empty());

    assert_eq!(
        ecrire(
            "alice",
            "PUT",
            format!("/titles/{serie}/seen"),
            json!({"seen": true})
        )
        .await,
        ok
    );
    assert_eq!(vus(saison(3).await), [true, true]);
    ecrire(
        "alice",
        "PUT",
        format!("/titles/{film}/progress"),
        json!({"position": 30, "duration": 100}),
    )
    .await;
    assert_eq!(
        ecrire(
            "alice",
            "PUT",
            format!("/titles/{film}/seen"),
            json!({"seen": true})
        )
        .await,
        ok
    );
    assert!(ids(get(&e, "alice", "/continue").await.json()).is_empty());
    assert_eq!(
        get(&e, "alice", &format!("/titles/{film}")).await.json()["progress"]["seen"],
        true
    );
    assert_eq!(
        get(&e, "bob", &format!("/titles/{film}")).await.json()["progress"],
        json!(null)
    );
    assert!(
        crate::badges::attribuer(e.state.pool(), None)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(compte(&e, "SELECT count(*) FROM regardes").await, 0);
    assert_eq!(compte(&e, "SELECT count(*) FROM vus").await, 0);
    assert!(
        crate::sablier::abandons(e.state.pool(), 0)
            .await
            .unwrap()
            .is_empty()
    );
    let importes = crate::sablier::historique(e.state.pool()).await.unwrap();
    assert_eq!(
        importes.iter().map(|e| e.donnees.nom()).collect::<Vec<_>>(),
        ["entracte.lecture"],
        "seules les 30 secondes lues du film"
    );

    let lectures = crate::sablier::Lectures::default();
    let regarder = |position: f64| {
        let e = &e;
        let (film, lectures) = (film.parse().unwrap(), &lectures);
        async move {
            crate::progression::rapporter(
                e.state.pool(),
                lectures,
                "sub-alice",
                film,
                position,
                100.0,
                Instant::now(),
                0.0,
            )
            .await
            .unwrap()
            .unwrap()
            .iter()
            .map(|e| e.donnees.nom())
            .collect::<Vec<_>>()
        }
    };
    assert_eq!(regarder(95.0).await, ["entracte.vu"], "vraiment regardé");
    assert_eq!(
        ids(get(&e, "alice", "/history").await.json()),
        [film.as_str()]
    );
    assert_eq!(
        ecrire(
            "alice",
            "PUT",
            format!("/titles/{film}/seen"),
            json!({"seen": false})
        )
        .await,
        ok
    );
    let fiche = get(&e, "alice", &format!("/titles/{film}")).await.json();
    assert_eq!(
        (fiche["progress"].clone(), fiche["seen_at"].clone()),
        (json!(null), json!(null))
    );
    assert_eq!(get(&e, "alice", "/history").await.json()["total"], 0);
    regarder(20.0).await;
    let fiche = get(&e, "alice", &format!("/titles/{film}")).await.json();
    assert_eq!(
        (
            fiche["progress"]["position"].clone(),
            fiche["progress"]["seen"].clone()
        ),
        (json!(20.0), json!(false))
    );
    assert!(
        !regarder(95.0).await.contains(&"entracte.vu"),
        "un titre n'est compté vu qu'une fois"
    );
    assert_eq!(get(&e, "alice", "/history").await.json()["total"], 1);

    assert_eq!(
        ecrire(
            "alice",
            "PUT",
            format!("/titles/{}/seen", s2[1]),
            json!({"seen": false})
        )
        .await,
        ok
    );
    assert_eq!(vus(saison(2).await), [true, false]);

    let absent = "00000000-0000-0000-0000-000000000001";
    for (chemin, corps, statut) in [
        (
            format!("/titles/{absent}/seen"),
            json!({"seen": true}),
            StatusCode::NOT_FOUND,
        ),
        (
            format!("/titles/{serie}/seasons/9/seen"),
            json!({"seen": true}),
            StatusCode::NOT_FOUND,
        ),
        (
            format!("/titles/{film}/seasons/1/seen"),
            json!({"seen": true}),
            StatusCode::NOT_FOUND,
        ),
        (
            format!("/titles/{film}/seen"),
            json!({}),
            StatusCode::BAD_REQUEST,
        ),
    ] {
        assert_eq!(
            ecrire("alice", "PUT", chemin.clone(), corps).await,
            statut,
            "{chemin}"
        );
    }
}

#[tokio::test]
async fn retirer_de_reprendre_et_de_l_historique() {
    let Some(e) = env().await else { return };
    synchro(&e).await;
    let film = id_de(&e, "Film A").await;
    let serie = id_de(&e, "La Série").await;
    let episodes = get(&e, "alice", &format!("/titles/{serie}/seasons/1/episodes"))
        .await
        .json();
    let e1 = episodes["items"][0]["id"].as_str().unwrap().to_string();
    let e2 = episodes["items"][1]["id"].as_str().unwrap().to_string();
    let ecrire = |qui: &'static str, methode: &'static str, chemin: String, corps: Value| {
        let e = &e;
        async move {
            appel(e, Some(qui), methode, &chemin, Some(corps))
                .await
                .statut
        }
    };
    let liste = |qui: &'static str, chemin: &'static str| {
        let e = &e;
        async move {
            get(e, qui, chemin).await.json()["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|i| i["id"].as_str().unwrap().to_string())
                .collect::<Vec<_>>()
        }
    };
    let ok = StatusCode::NO_CONTENT;
    for qui in ["alice", "bob"] {
        for (id, position) in [(&film, 10), (&e1, 39)] {
            ecrire(
                qui,
                "PUT",
                format!("/titles/{id}/progress"),
                json!({"position": position, "duration": 40}),
            )
            .await;
        }
        assert_eq!(liste(qui, "/continue").await, [e2.clone(), film.clone()]);
    }
    for id in [&film, &e2] {
        assert_eq!(
            ecrire(
                "alice",
                "DELETE",
                format!("/titles/{id}/continue"),
                json!({})
            )
            .await,
            ok
        );
    }
    assert!(liste("alice", "/continue").await.is_empty());
    assert_eq!(liste("bob", "/continue").await.len(), 2);
    assert_eq!(liste("alice", "/history").await, [e1.as_str()]);
    assert_eq!(
        get(&e, "alice", &format!("/titles/{film}")).await.json()["progress"]["position"],
        10.0
    );
    ecrire(
        "alice",
        "PUT",
        format!("/titles/{e2}/progress"),
        json!({"position": 12, "duration": 40}),
    )
    .await;
    assert_eq!(
        liste("alice", "/continue").await,
        [e2.as_str()],
        "une nouvelle lecture remet la série dans Reprendre"
    );

    assert_eq!(
        ecrire(
            "alice",
            "DELETE",
            "/history".into(),
            json!({"titles": [e1]})
        )
        .await,
        ok
    );
    assert_eq!(
        get(&e, "alice", "/history").await.json(),
        json!({"items": [], "total": 0})
    );
    assert_eq!(liste("bob", "/history").await, [e1.as_str()]);
    assert_eq!(
        get(&e, "alice", &format!("/titles/{e1}")).await.json()["progress"]["seen"],
        true,
        "retiré de l'historique mais toujours vu"
    );
    ecrire(
        "alice",
        "PUT",
        format!("/titles/{e1}/progress"),
        json!({"position": 39, "duration": 40}),
    )
    .await;
    assert_eq!(liste("alice", "/history").await, [e1.as_str()]);

    for corps in [
        json!({}),
        json!({"titles": []}),
        json!({"titles": ["x"]}),
        json!({"titles": [1]}),
    ] {
        assert_eq!(
            ecrire("alice", "DELETE", "/history".into(), corps.clone()).await,
            StatusCode::BAD_REQUEST,
            "{corps}"
        );
    }
    let absent = "00000000-0000-0000-0000-000000000001";
    assert_eq!(
        ecrire(
            "alice",
            "DELETE",
            format!("/titles/{absent}/continue"),
            json!({})
        )
        .await,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn reprendre_suit_la_derniere_lecture_de_la_serie() {
    let Some(e) = env().await else { return };
    synchro(&e).await;
    let serie = id_de(&e, "La Série").await;
    let episodes = get(&e, "alice", &format!("/titles/{serie}/seasons/1/episodes"))
        .await
        .json();
    let e1 = episodes["items"][0]["id"].as_str().unwrap().to_string();
    let e2 = episodes["items"][1]["id"].as_str().unwrap().to_string();
    let lire = async |id: &str, position: u32| {
        let corps = json!({"position": position, "duration": 40});
        let chemin = format!("/titles/{id}/progress");
        appel(&e, Some("alice"), "PUT", &chemin, Some(corps)).await;
    };
    let reprendre = async || {
        get(&e, "alice", "/continue").await.json()["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["id"].as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    lire(&e1, 10).await;
    lire(&e2, 10).await;
    assert_eq!(
        reprendre().await,
        [e2.as_str()],
        "une seule entrée par série"
    );
    lire(&e1, 12).await;
    assert_eq!(
        reprendre().await,
        [e1.as_str()],
        "on revoit un épisode plus ancien"
    );
    lire(&e2, 39).await;
    assert!(
        reprendre().await.is_empty(),
        "un épisode entamé puis dépassé n'est plus proposé"
    );
}

#[tokio::test]
async fn reponses_identiques_sans_redis_ou_avec_redis_arrete() {
    let Some(e) = env().await else { return };
    synchro(&e).await;
    assert!(!e.state.emetteur().actif());
    let emetteur = commun::emission::Emetteur::depuis(Some("redis://127.0.0.1:1"), None);
    assert!(emetteur.actif());
    let arrete = routes::routeur(AppState::avec_emetteur(
        e.state.config().clone(),
        e.state.pool().clone(),
        emetteur,
    ));
    let a = id_de(&e, "Film A").await;
    let serie = id_de(&e, "La Série").await;
    let episodes = get(&e, "alice", &format!("/titles/{serie}/seasons/1/episodes"))
        .await
        .json();
    let e1 = episodes["items"][0]["id"].as_str().unwrap().to_string();
    sqlx::query(
        "INSERT INTO intros (titre_id, fichier_id, debut, fin)
         SELECT titre_id, id, 10, 40 FROM fichiers WHERE titre_id = $1::uuid",
    )
    .bind(&e1)
    .execute(e.state.pool())
    .await
    .unwrap();
    let progres = |id: &str, p: f64, d: f64| {
        (
            "PUT",
            format!("/titles/{id}/progress"),
            Some(json!({"position": p, "duration": d})),
        )
    };
    let appels = [
        progres(&a, 10.0, 100.0),
        progres(&a, 20.0, 100.0),
        progres(&a, 95.0, 100.0),
        progres(&e1, 39.0, 40.0),
        progres(&serie, 1.0, 10.0),
        progres(&a, -1.0, 100.0),
        ("POST", format!("/titles/{e1}/intro-skipped"), None),
        ("POST", format!("/titles/{a}/intro-skipped"), None),
        ("POST", "/titles/inconnu/intro-skipped".to_string(), None),
        ("POST", format!("/titles/{a}/outro-skipped"), None),
        ("POST", format!("/titles/{serie}/outro-skipped"), None),
        ("GET", "/badges".to_string(), None),
    ];
    let mut passes = Vec::new();
    for app in [&e.app, &arrete] {
        let debut = Instant::now();
        let mut reponses = Vec::new();
        for _ in 0..20 {
            for (methode, chemin, corps) in &appels {
                let b = Request::builder()
                    .method(*methode)
                    .uri(chemin)
                    .header("authorization", "Bearer alice")
                    .header("content-type", "application/json");
                let corps = corps
                    .as_ref()
                    .map_or_else(Body::empty, |v| Body::from(v.to_string()));
                let r = requete(app, b.body(corps).unwrap()).await;
                reponses.push((r.statut, r.texte()));
            }
        }
        passes.push((reponses, debut.elapsed()));
    }
    let statuts: Vec<u16> = passes[0].0[..appels.len()]
        .iter()
        .map(|r| r.0.as_u16())
        .collect();
    assert_eq!(
        statuts,
        [204, 204, 204, 204, 404, 400, 204, 404, 404, 204, 404, 200]
    );
    assert_eq!(passes[0].0[11].1, r#"{"items":[]}"#);
    assert_eq!(passes[0].0, passes[1].0);
    assert!(
        passes[1].1 < passes[0].1 + Duration::from_secs(1),
        "{:?} sans Redis, {:?} avec Redis arrêté",
        passes[0].1,
        passes[1].1
    );
    let h = get(&e, "alice", "/history").await.json();
    assert_eq!(h["total"], 2);
}

fn cles_navigateur() -> (String, String) {
    use base64::Engine;
    use ring::rand::SystemRandom;
    let rng = SystemRandom::new();
    let k =
        ring::agreement::EphemeralPrivateKey::generate(&ring::agreement::ECDH_P256, &rng).unwrap();
    let p = k.compute_public_key().unwrap();
    let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    (b64.encode(p.as_ref()), b64.encode([5u8; 16]))
}

fn cles_vapid() -> (String, String) {
    use base64::Engine;
    use ring::{
        rand::SystemRandom,
        signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair},
    };
    let rng = SystemRandom::new();
    let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng).unwrap();
    let paire =
        EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, pkcs8.as_ref(), &rng).unwrap();
    let fin = pkcs8.as_ref().len() - 65 - 5;
    let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    (
        b64.encode(&pkcs8.as_ref()[fin - 32..fin]),
        b64.encode(paire.public_key().as_ref()),
    )
}

#[tokio::test]
async fn recherche_demandes_administration_et_notifications() {
    let (privee, publique) = cles_vapid();
    let Some(e) = env_avec(move |c| {
        c.vapid_privee = privee;
        c.vapid_publique = publique;
        c.vapid_sujet = "admin@plbls.fr".into();
    })
    .await
    else {
        return;
    };
    synchro(&e).await;
    let push = faux_avec_entetes(|r| {
        if r.chemin == "/mort" {
            (410, vec![], vec![])
        } else {
            (201, vec![], vec![])
        }
    })
    .await;
    let (p256dh, auth) = cles_navigateur();
    for (qui, chemin) in [
        ("alice", "/alice"),
        ("alice", "/mort"),
        ("bob", "/bob"),
        ("carole", "/carole"),
    ] {
        let r = appel(&e, Some(qui), "PUT", "/push/subscription", Some(json!({"endpoint": format!("{}{chemin}", push.url), "keys": {"p256dh": p256dh, "auth": auth}}))).await;
        assert_eq!(r.statut, StatusCode::NO_CONTENT, "{}", r.texte());
    }
    assert_eq!(
        appel(
            &e,
            Some("alice"),
            "PUT",
            "/push/subscription",
            Some(json!({"endpoint": "ftp://x", "keys": {}}))
        )
        .await
        .statut,
        StatusCode::BAD_REQUEST
    );
    assert!(get(&e, "alice", "/push/key").await.json()["key"].is_string());

    let s = get(&e, "alice", "/search?q=film").await;
    assert_eq!(s.statut, StatusCode::OK);
    sans_fuite(&e, &s.texte(), "/search");
    let sj = s.json();
    let items = sj["items"].as_array().unwrap();
    let a = items.iter().find(|i| i["title"] == "Film A").unwrap();
    let c = items.iter().find(|i| i["title"] == "Film C").unwrap();
    assert_eq!(
        (a["present"].clone(), a["requestable"].clone()),
        (json!(true), json!(false))
    );
    assert_eq!(
        (
            c["present"].clone(),
            c["requestable"].clone(),
            c["id"].clone()
        ),
        (json!(false), json!(true), Value::Null)
    );
    assert_eq!(c["poster_url"], "/images/tmdb/a103.jpg");
    assert_eq!(
        get(&e, "alice", "/images/tmdb/a103.jpg").await.texte(),
        "IMG-a103.jpg"
    );
    assert!(!items.iter().any(|i| i["title"] == "Quelqu'un"));
    assert_eq!(items.iter().filter(|i| i["title"] == "La Série").count(), 1);

    let demande = |qui: &'static str, corps: Value| {
        let e = &e;
        async move { appel(e, Some(qui), "POST", "/requests", Some(corps)).await }
    };
    assert_eq!(
        demande("alice", json!({"kind": "movie", "tmdb_id": 101}))
            .await
            .statut,
        StatusCode::CONFLICT
    );
    assert_eq!(
        demande("carole", json!({"kind": "movie", "tmdb_id": 103}))
            .await
            .statut,
        StatusCode::FORBIDDEN
    );
    let r = demande("alice", json!({"kind": "movie", "tmdb_id": 103})).await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    let id_c = r.json()["id"].as_str().unwrap().to_string();
    let r = demande("bob", json!({"kind": "movie", "tmdb_id": 103})).await;
    assert_eq!(
        (
            r.statut,
            r.json()["id"].clone(),
            r.json()["joined_existing"].clone()
        ),
        (StatusCode::OK, json!(id_c), json!(true))
    );
    let serie = demande(
        "alice",
        json!({"kind": "series", "tmdb_id": 201, "seasons": [2]}),
    )
    .await;
    assert_eq!(serie.statut, StatusCode::CREATED, "{}", serie.texte());
    let id_s = serie.json()["id"].as_str().unwrap().to_string();
    assert_eq!(serie.json()["seasons"], json!([2]));
    assert_eq!(
        demande(
            "alice",
            json!({"kind": "series", "tmdb_id": 201, "seasons": [1]})
        )
        .await
        .statut,
        StatusCode::CONFLICT
    );
    assert_eq!(
        demande(
            "alice",
            json!({"kind": "series", "tmdb_id": 201, "seasons": [9]})
        )
        .await
        .statut,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        demande("alice", json!({"kind": "series", "tmdb_id": 201}))
            .await
            .statut,
        StatusCode::CREATED
    );
    let saisons = get(&e, "alice", "/search/series/201").await.json();
    assert_eq!(saisons["seasons"][0]["complete"], true);
    assert_eq!(saisons["seasons"][1]["request_state"], "en_attente");

    let s = get(&e, "alice", "/search?q=film").await.json();
    let c = s["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["title"] == "Film C")
        .unwrap()
        .clone();
    assert_eq!(c["request"]["state"], "en_attente");

    let d = get(&e, "alice", "/discover").await;
    assert_eq!(d.statut, StatusCode::OK, "{}", d.texte());
    sans_fuite(&e, &d.texte(), "/discover");
    let dj = d.json();
    let titres: Vec<(&str, bool)> = dj["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| (i["title"].as_str().unwrap(), i["present"] == true))
        .collect();
    assert_eq!(
        titres,
        [("Film A", true), ("La Série", true), ("Film C", false)]
    );
    assert!(dj["items"][0]["id"].is_string());
    assert_eq!(dj["items"][2]["overview"], "Un film absent");
    assert_eq!(dj["items"][2]["genres"], json!(["Horreur"]));
    assert_eq!(dj["items"][2]["backdrop_url"], "/images/tmdb/f103.jpg");
    assert_eq!(dj["items"][2]["request"]["state"], "en_attente");
    assert_eq!(dj["more"], true);
    assert_eq!(
        dj["genres"],
        json!(["Drame", "Fantastique", "Horreur", "Science-Fiction"])
    );
    let d = get(&e, "alice", "/discover?kind=series&genre=Horreur")
        .await
        .json();
    assert_eq!(
        (d["items"].clone(), d["more"].clone()),
        (json!([]), json!(false))
    );
    for faux in [
        "kind=x", "sort=x", "year=x", "page=0", "page=501", "genre=x",
    ] {
        assert_eq!(
            get(&e, "alice", &format!("/discover?{faux}")).await.statut,
            StatusCode::BAD_REQUEST,
            "{faux}"
        );
    }

    let corrigee = get(&e, "alice", "/search?q=dardevil").await;
    assert_eq!(corrigee.statut, StatusCode::OK);
    sans_fuite(&e, &corrigee.texte(), "/search");
    let titres: Vec<Value> = corrigee.json()["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["title"].clone())
        .collect();
    assert_eq!(
        titres,
        [
            json!("Marvel's Daredevil"),
            json!("Daredevil"),
            json!("Dark Devil")
        ]
    );

    let mes = get(&e, "bob", "/requests/mine").await;
    assert_eq!(mes.json()["items"].as_array().unwrap().len(), 1);
    assert!(mes.json()["items"][0].get("sent").is_none());
    assert_eq!(
        get(&e, "alice", "/admin/requests").await.statut,
        StatusCode::UNAUTHORIZED
    );
    let liste = get(&e, "admin", "/admin/requests?state=en_attente").await;
    sans_fuite(&e, &liste.texte(), "/admin/requests");
    let lj = liste.json();
    let dc = lj["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["id"] == json!(id_c))
        .unwrap()
        .clone();
    assert_eq!(dc["requesters"].as_array().unwrap().len(), 2);
    assert_eq!(dc["requesters"][1]["sub"], "sub-bob");
    assert_eq!(
        get(&e, "admin", "/admin/requests?requester=bob")
            .await
            .json()["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        get(&e, "admin", "/admin/requests?state=nope").await.statut,
        StatusCode::BAD_REQUEST
    );

    assert_eq!(
        appel(
            &e,
            Some("admin"),
            "POST",
            &format!("/admin/requests/{id_s}/refuse"),
            Some(json!({"reason": " "}))
        )
        .await
        .statut,
        StatusCode::BAD_REQUEST
    );

    e.monde.lock().unwrap().radarr_ajouts_refuses = true;
    let r = appel(
        &e,
        Some("admin"),
        "POST",
        &format!("/admin/requests/{id_c}/accept"),
        None,
    )
    .await;
    assert_eq!(r.statut, StatusCode::OK);
    assert_eq!(
        (r.json()["state"].clone(), r.json()["sent"].clone()),
        (json!("acceptee"), json!(false))
    );
    assert!(r.json()["send_error"].as_str().unwrap().contains("400"));
    e.monde.lock().unwrap().radarr_ajouts_refuses = false;
    assert_eq!(
        get(&e, "alice", "/admin/requests/options?kind=movie")
            .await
            .statut,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        get(&e, "admin", "/admin/requests/options").await.statut,
        StatusCode::BAD_REQUEST
    );
    let options = get(&e, "admin", "/admin/requests/options?kind=movie")
        .await
        .json();
    assert_eq!(
        options,
        json!({
            "folders": [{"path": "/movies", "free": 5000}, {"path": "/movies-4k", "free": 90}],
            "profiles": [{"id": 7, "name": "HD-1080p"}, {"id": 9, "name": "Ultra-HD"}],
            "tags": [{"id": 2, "label": "vf"}],
            "defaults": {"folder": "/movies", "profile": 7, "tags": [], "availability": null},
        })
    );
    for mauvais in [
        json!({"folder": 3}),
        json!({"profile": "hd"}),
        json!({"tags": [0]}),
    ] {
        let r = appel(
            &e,
            Some("admin"),
            "POST",
            &format!("/admin/requests/{id_c}/accept"),
            Some(mauvais),
        )
        .await;
        assert_eq!(r.statut, StatusCode::BAD_REQUEST, "{}", r.texte());
    }
    let r = appel(
        &e,
        Some("admin"),
        "POST",
        &format!("/admin/requests/{id_c}/accept"),
        Some(json!({"folder": "/ailleurs"})),
    )
    .await;
    assert_eq!(
        (r.json()["sent"].clone(), r.json()["send_error"].clone()),
        (json!(false), json!("emplacement inconnu"))
    );
    let r = appel(
        &e,
        Some("admin"),
        "POST",
        &format!("/admin/requests/{id_c}/accept"),
        Some(json!({"folder": "/movies-4k", "profile": 9, "tags": [2]})),
    )
    .await;
    assert_eq!(
        (r.json()["sent"].clone(), r.json()["send_error"].clone()),
        (json!(true), Value::Null)
    );
    let ajout = e
        .radarr
        .requetes()
        .into_iter()
        .rfind(|r| r.methode == "POST" && r.chemin == "/api/v3/movie")
        .unwrap()
        .json();
    assert_eq!(
        (
            ajout["tmdbId"].clone(),
            ajout["qualityProfileId"].clone(),
            ajout["rootFolderPath"].clone(),
            ajout["tags"].clone()
        ),
        (json!(103), json!(9), json!("/movies-4k"), json!([2]))
    );
    assert_eq!(ajout["addOptions"]["searchForMovie"], true);
    assert_eq!(
        appel(
            &e,
            Some("admin"),
            "POST",
            &format!("/admin/requests/{id_c}/accept"),
            None
        )
        .await
        .statut,
        StatusCode::CONFLICT
    );

    let r = appel(
        &e,
        Some("admin"),
        "POST",
        &format!("/admin/requests/{id_s}/accept"),
        None,
    )
    .await;
    assert_eq!(r.json()["sent"], true, "{}", r.texte());
    let req = e.sonarr.requetes();
    let maj = req.iter().find(|r| r.methode == "PUT").unwrap().json();
    assert_eq!(
        maj["seasons"],
        json!([{"seasonNumber": 1, "monitored": true}, {"seasonNumber": 2, "monitored": true}])
    );
    let cmd = req
        .iter()
        .find(|r| r.chemin == "/api/v3/command")
        .unwrap()
        .json();
    assert_eq!(
        cmd,
        json!({"name": "SeasonSearch", "seriesId": SONARR_ID, "seasonNumber": 2})
    );

    let recus = |chemin: &str| {
        push.requetes()
            .iter()
            .filter(|r| r.chemin == chemin)
            .count()
    };
    attendre(
        || recus("/alice") == 2 && recus("/bob") == 1,
        "push d'acceptation",
    )
    .await;

    let entiere = get(&e, "admin", "/admin/requests?state=en_attente")
        .await
        .json()["items"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let r = appel(
        &e,
        Some("admin"),
        "POST",
        &format!("/admin/requests/{entiere}/refuse"),
        Some(json!({"reason": "Saisons déjà demandées"})),
    )
    .await;
    assert_eq!(
        (r.statut, r.json()["state"].clone()),
        (StatusCode::OK, json!("refusee"))
    );
    let mes = get(&e, "alice", "/requests/mine").await.json();
    let refusee = mes["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["id"] == json!(entiere))
        .unwrap()
        .clone();
    assert_eq!(refusee["reason"], "Saisons déjà demandées");
    attendre(|| recus("/alice") == 3, "push de refus").await;
    assert_eq!((recus("/bob"), recus("/carole")), (1, 0));
    let limite = Instant::now() + Duration::from_secs(20);
    let restants = loop {
        let restants: Vec<String> =
            sqlx::query_scalar("SELECT endpoint FROM abonnements_push ORDER BY endpoint")
                .fetch_all(e.state.pool())
                .await
                .unwrap();
        if !restants.iter().any(|x| x.ends_with("/mort")) {
            break restants;
        }
        assert!(
            Instant::now() < limite,
            "abonnement refusé retiré : {restants:?}"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    assert_eq!(restants.len(), 3);
    let notifs = get(&e, "alice", "/notifications").await.json();
    assert_eq!(notifs["items"][0]["kind"], "refusee");
    assert_eq!(
        get(
            &e,
            "alice",
            &format!("/notifications?after={}", notifs["last_id"])
        )
        .await
        .json()["items"]
            .as_array()
            .unwrap()
            .len(),
        0
    );

    let avant = push.appels();
    e.monde.lock().unwrap().films.push(film_radarr(
        103,
        "Film C",
        Some("/movies/Film C/Film.C.mkv"),
    ));
    e.monde.lock().unwrap().episodes = vec![
        (1, 1, true),
        (1, 2, true),
        (2, 1, true),
        (2, 2, true),
        (2, 3, true),
    ];
    std::fs::create_dir_all(medias().join("series/La Serie")).unwrap();
    for n in 1..=3 {
        let dest = medias().join(format!("series/La Serie/S02E0{n}.mkv"));
        if !dest.exists() {
            std::fs::copy(medias().join("series/La Serie/S01E01.mkv"), dest).unwrap();
        }
    }
    synchro(&e).await;
    for qui in ["alice", "bob"] {
        let mes = get(&e, qui, "/requests/mine").await.json();
        let d = mes["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["id"] == json!(id_c))
            .unwrap()
            .clone();
        assert_eq!(d["state"], "disponible", "{qui} : {mes}");
        assert!(d["title_id"].is_string());
    }
    let mes = get(&e, "alice", "/requests/mine").await.json();
    assert_eq!(
        mes["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["id"] == json!(id_s))
            .unwrap()["state"],
        "disponible"
    );
    attendre(
        || {
            push.requetes()
                .iter()
                .skip(avant)
                .any(|r| r.chemin == "/bob")
        },
        "push de disponibilité",
    )
    .await;
    assert!(
        !push
            .requetes()
            .iter()
            .skip(avant)
            .any(|r| r.chemin == "/carole")
    );
    sans_fuite(
        &e,
        &get(&e, "alice", "/requests/mine").await.texte(),
        "/requests/mine",
    );
    for chemin in ["/alice", "/bob"] {
        let r = push
            .requetes()
            .into_iter()
            .rfind(|r| r.chemin == chemin)
            .unwrap();
        assert_eq!(r.entete("content-encoding"), "aes128gcm");
    }
}

async fn env_notifie() -> Option<(Env, Faux)> {
    let (privee, publique) = cles_vapid();
    let e = env_avec(move |c| {
        c.vapid_privee = privee;
        c.vapid_publique = publique;
        c.vapid_sujet = "admin@plbls.fr".into();
    })
    .await?;
    e.droits
        .lock()
        .unwrap()
        .insert("sub-chef".into(), vec!["access", "request", "admin"]);
    let push = faux_avec_entetes(|_| (201, vec![], vec![])).await;
    let (p256dh, auth) = cles_navigateur();
    for qui in ["alice", "bob", "carole", "admin", "chef"] {
        let r = appel(&e, Some(qui), "PUT", "/push/subscription", Some(json!({"endpoint": format!("{}/{qui}", push.url), "keys": {"p256dh": p256dh, "auth": auth}}))).await;
        assert_eq!(r.statut, StatusCode::NO_CONTENT, "{}", r.texte());
    }
    Some((e, push))
}

async fn demander(e: &Env, qui: &str, corps: Value) -> Rep {
    appel(e, Some(qui), "POST", "/requests", Some(corps)).await
}

async fn prevenus(e: &Env, nombre: usize) -> Vec<(String, String)> {
    let limite = Instant::now() + Duration::from_secs(20);
    loop {
        let l: Vec<(String, String)> =
            sqlx::query_as("SELECT genre, sub FROM notifications ORDER BY genre, sub")
                .fetch_all(e.state.pool())
                .await
                .unwrap();
        if l.len() >= nombre {
            return l;
        }
        assert!(Instant::now() < limite, "{nombre} attendues : {l:?}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn paires(l: &[(&str, &str)]) -> Vec<(String, String)> {
    l.iter()
        .map(|(g, s)| (g.to_string(), format!("sub-{s}")))
        .collect()
}

#[tokio::test]
async fn nouvelle_demande_annoncee_aux_seuls_administrateurs_confirmes() {
    let Some((e, push)) = env_notifie().await else {
        return;
    };
    e.droits.lock().unwrap().insert("panne".into(), vec![]);
    let film = json!({"kind": "movie", "tmdb_id": 103});
    let r = demander(&e, "alice", film.clone()).await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    let verifications = || {
        e._aegis
            .requetes()
            .iter()
            .filter(|r| r.chemin == "/v1/check/batch")
            .count()
    };
    attendre(|| verifications() == 1, "droits demandés à aegis").await;
    e.droits.lock().unwrap().remove("panne");
    assert_eq!(demander(&e, "bob", film).await.statut, StatusCode::OK);

    let r = demander(
        &e,
        "alice",
        json!({"kind": "series", "tmdb_id": 201, "seasons": [2]}),
    )
    .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    assert_eq!(
        prevenus(&e, 2).await,
        paires(&[("nouvelle", "admin"), ("nouvelle", "chef")]),
        "ni l'auteur, ni une personne sans le droit, ni la demande faite quand aegis était en panne"
    );
    attendre(|| push.appels() == 2, "push aux administrateurs").await;
    let notifs = get(&e, "chef", "/notifications").await.json();
    assert_eq!(
        (
            notifs["items"][0]["title"].clone(),
            notifs["items"][0]["body"].clone()
        ),
        (
            json!("Nouvelle demande : La Série"),
            json!("Demandé par alice")
        )
    );

    assert_eq!(
        get(&e, "bob", "/me").await.json()["permissions"]["admin"],
        false
    );
    {
        let mut d = e.droits.lock().unwrap();
        d.insert("sub-chef".into(), vec!["access"]);
        d.insert("sub-bob".into(), vec!["access", "request", "admin"]);
    }
    let r = demander(&e, "admin", json!({"kind": "series", "tmdb_id": 201})).await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    assert_eq!(
        prevenus(&e, 3).await,
        paires(&[
            ("nouvelle", "admin"),
            ("nouvelle", "bob"),
            ("nouvelle", "chef")
        ]),
        "le droit est relu à chaque demande et l'administrateur auteur n'est pas prévenu"
    );
    attendre(|| push.appels() == 3, "push au nouvel administrateur").await;
}

#[tokio::test]
async fn acceptation_annoncee_une_seule_fois_aux_demandeurs() {
    let Some((e, _push)) = env_notifie().await else {
        return;
    };
    e.droits.lock().unwrap().insert("panne".into(), vec![]);
    let accepter = |id: String| {
        let e = &e;
        async move {
            let r = appel(
                e,
                Some("admin"),
                "POST",
                &format!("/admin/requests/{id}/accept"),
                None,
            )
            .await;
            assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
            r.json()
        }
    };
    let creer = |qui: &'static str, corps: Value| {
        let e = &e;
        async move {
            let r = demander(e, qui, corps).await;
            assert!(r.statut.is_success(), "{}", r.texte());
            r.json()["id"].as_str().unwrap().to_string()
        }
    };
    let film = json!({"kind": "movie", "tmdb_id": 103});
    let id = creer("alice", film.clone()).await;
    for qui in ["bob", "admin"] {
        creer(qui, film.clone()).await;
    }
    e.monde.lock().unwrap().radarr_ajouts_refuses = true;
    assert_eq!(accepter(id.clone()).await["sent"], false);
    let attendues = paires(&[("acceptee", "alice"), ("acceptee", "bob")]);
    assert_eq!(prevenus(&e, 2).await, attendues);
    e.monde.lock().unwrap().radarr_ajouts_refuses = false;
    assert_eq!(accepter(id).await["sent"], true);

    let deja_la = creer("chef", film.clone()).await;
    sqlx::query("UPDATE demandes SET etat = 'en_attente' WHERE id = $1::uuid")
        .bind(&deja_la)
        .execute(e.state.pool())
        .await
        .unwrap();
    sqlx::query("DELETE FROM demandeurs WHERE sub <> 'sub-chef'")
        .execute(e.state.pool())
        .await
        .unwrap();
    synchro(&e).await;
    sqlx::query("UPDATE titres SET tmdb_id = 103 WHERE genre = 'film' AND tmdb_id = 101")
        .execute(e.state.pool())
        .await
        .unwrap();
    assert_eq!(accepter(deja_la).await["state"], "disponible");
    let mut toutes = attendues;
    toutes.extend(paires(&[("disponible", "chef")]));
    assert_eq!(
        prevenus(&e, 3).await,
        toutes,
        "ni renvoi, ni acceptation en plus de la disponibilité"
    );
}

#[tokio::test]
async fn vingt_demandes_en_attente_au_plus_par_personne() {
    let Some(e) = env().await else { return };
    let remplir = |sub: &'static str, base: i64, nombre: i64| {
        let pool = e.state.pool().clone();
        async move {
            sqlx::query(
                "WITH d AS (INSERT INTO demandes (genre, tmdb_id, titre)
                   SELECT 'film', $2 + n, 'Film' FROM generate_series(1, $3) n RETURNING id)
                 INSERT INTO demandeurs (demande_id, sub) SELECT id, $1 FROM d",
            )
            .bind(sub)
            .bind(base)
            .bind(nombre)
            .execute(&pool)
            .await
            .unwrap();
        }
    };
    remplir("sub-alice", 10_000, 19).await;
    remplir("sub-admin", 20_000, 25).await;
    let film = json!({"kind": "movie", "tmdb_id": 103});
    let saison = json!({"kind": "series", "tmdb_id": 201, "seasons": [2]});
    let (a, b) = tokio::join!(
        demander(&e, "alice", film.clone()),
        demander(&e, "alice", saison.clone())
    );
    let mut statuts = [a.statut, b.statut];
    statuts.sort();
    assert_eq!(statuts, [StatusCode::CREATED, StatusCode::CONFLICT]);
    let (acceptee, refus, corps) = if a.statut == StatusCode::CREATED {
        (film, b, saison)
    } else {
        (saison, a, film)
    };
    assert_eq!(refus.json()["error"], "too_many_pending");
    assert!(refus.texte().contains("20 demandes en attente"));
    assert_eq!(
        demander(&e, "alice", acceptee).await.statut,
        StatusCode::OK,
        "redemander un titre déjà demandé reste possible"
    );
    let en_attente = compte(
        &e,
        "SELECT count(*) FROM demandes WHERE tmdb_id IN (103, 201)",
    )
    .await;
    assert_eq!(en_attente, 1, "la demande refusée n'est pas gardée");

    let r = demander(&e, "admin", corps.clone()).await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    assert_eq!(
        demander(&e, "alice", corps.clone()).await.statut,
        StatusCode::CONFLICT
    );
    sqlx::query("UPDATE demandes SET etat = 'acceptee' WHERE tmdb_id = 10001")
        .execute(e.state.pool())
        .await
        .unwrap();
    assert_eq!(demander(&e, "alice", corps).await.statut, StatusCode::OK);
}

#[tokio::test]
async fn acceptation_d_un_titre_deja_dans_radarr() {
    let Some(e) = env().await else { return };
    let mut film = film_radarr(103, "Film C", None);
    film["hasFile"] = json!(true);
    film["qualityProfileId"] = json!(7);
    film["tags"] = json!([]);
    film["path"] = json!("/movies/Film C (2022)");
    film["rootFolderPath"] = json!("/movies");
    e.monde.lock().unwrap().films.push(film);
    let r = demander(&e, "alice", json!({"kind": "movie", "tmdb_id": 103})).await;
    let id = r.json()["id"].as_str().unwrap().to_string();
    let r = appel(
        &e,
        Some("admin"),
        "POST",
        &format!("/admin/requests/{id}/accept"),
        Some(json!({"folder": "/movies-4k", "profile": 9, "tags": [2]})),
    )
    .await;
    assert_eq!(
        (r.json()["sent"].clone(), r.json()["folder_kept"].clone()),
        (json!(true), json!(true)),
        "{}",
        r.texte()
    );
    let maj = e
        .radarr
        .requetes()
        .into_iter()
        .find(|r| r.methode == "PUT")
        .unwrap();
    assert_eq!(maj.query, "");
    let maj = maj.json();
    assert_eq!(
        (
            maj["qualityProfileId"].clone(),
            maj["tags"].clone(),
            maj["path"].clone()
        ),
        (json!(9), json!([2]), json!("/movies/Film C (2022)"))
    );
}

#[tokio::test]
async fn titre_pour_le_salon_cinema_d_estompe() {
    let Some(e) = env().await else { return };
    synchro(&e).await;
    let serie = id_de(&e, "La Série").await;
    let episodes = get(&e, "alice", &format!("/titles/{serie}/seasons/1/episodes"))
        .await
        .json();
    let e1 = episodes["items"][0]["id"].as_str().unwrap().to_string();
    let service = [("authorization", "Bearer jeton-service-estompe")];
    let r = appel_avec(
        &e,
        None,
        "GET",
        &format!("/internal/titles/{e1}?sub=sub-alice"),
        None,
        &service,
    )
    .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let v = r.json();
    assert_eq!(v["title"], "La Série · S1E1 · Pilote");
    assert_eq!(v["allowed"], true);
    assert_eq!(v["next"].as_array().unwrap().len(), 1);
    assert_eq!(v["next"][0]["title"], "La Série · S1E2 · Suite");
    sans_fuite(&e, &r.texte(), "/internal/titles");
    let r = appel_avec(
        &e,
        None,
        "GET",
        &format!("/internal/titles/{e1}?sub=sub-inconnu"),
        None,
        &service,
    )
    .await;
    assert_eq!(r.json()["allowed"], false);
    let r = appel_avec(
        &e,
        None,
        "GET",
        "/internal/titles/00000000-0000-0000-0000-000000000009?sub=sub-alice",
        None,
        &service,
    )
    .await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
    assert_eq!(
        appel_avec(
            &e,
            None,
            "GET",
            &format!("/internal/titles/{serie}?sub=sub-alice"),
            None,
            &service
        )
        .await
        .statut,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        appel_avec(
            &e,
            None,
            "GET",
            &format!("/internal/titles/{e1}"),
            None,
            &service
        )
        .await
        .statut,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        appel_avec(
            &e,
            None,
            "GET",
            &format!("/internal/titles/{e1}?sub=x"),
            None,
            &[("authorization", "Bearer faux")]
        )
        .await
        .statut,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn webhook_declenche_la_synchronisation() {
    let Some(e) = env().await else { return };
    assert_eq!(
        appel(&e, None, "POST", "/webhooks/radarr?token=faux", None)
            .await
            .statut,
        StatusCode::UNAUTHORIZED
    );
    use base64::Engine;
    let basic = format!(
        "Basic {}",
        base64::engine::general_purpose::STANDARD.encode("radarr:jeton-webhook")
    );
    for (chemin, entetes) in [
        ("/webhooks/radarr?token=jeton-webhook", vec![]),
        ("/webhooks/sonarr", vec![("authorization", basic.as_str())]),
        (
            "/webhooks/radarr",
            vec![("authorization", "Bearer jeton-webhook")],
        ),
    ] {
        assert_eq!(
            appel_avec(&e, None, "POST", chemin, None, &entetes)
                .await
                .statut,
            StatusCode::NO_CONTENT,
            "{chemin}"
        );
    }
    let limite = Instant::now() + Duration::from_secs(30);
    loop {
        if get(&e, "alice", "/library").await.json()["total"] == 2 {
            break;
        }
        assert!(Instant::now() < limite, "synchronisation non lancée");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

fn melodie(base: u32, pas: u32, rythme: &str, haut: u32, cycle: u32, duree: u32) -> String {
    format!(
        "aevalsrc='0.5*sin(2*PI*t*({base}+{pas}*floor(mod(t*{rythme}\\,7))))+0.3*sin(2*PI*t*({haut}+90*floor(mod(t*3.3\\,{cycle}))))':d={duree}:s=22050"
    )
}

fn episodes_avec_intro() -> &'static [std::path::PathBuf; 4] {
    static FICHIERS: OnceLock<(tempfile::TempDir, [std::path::PathBuf; 4])> = OnceLock::new();
    &FICHIERS
        .get_or_init(|| {
            let d = tempfile::tempdir().unwrap();
            let fichiers = [
                (3, 6, 210, 410),
                (8, 4, 250, 470),
                (1, 9, 290, 530),
                (5, 3, 230, 590),
            ]
            .map(|(avant, apres, a, b)| {
                let dest = d.path().join(format!("{avant}-{apres}.mkv"));
                let duree = avant + 12 + apres + 9;
                generer(
                    &dest,
                    &[
                        "-f",
                        "lavfi",
                        "-i",
                        &melodie(a, 70, "5", 500, 4, avant),
                        "-f",
                        "lavfi",
                        "-i",
                        &melodie(330, 110, "4", 660, 5, 12),
                        "-f",
                        "lavfi",
                        "-i",
                        &melodie(b, 130, "2.5", 900, 6, apres),
                        "-f",
                        "lavfi",
                        "-i",
                        &melodie(1500, 120, "3", 250, 3, 9),
                        "-f",
                        "lavfi",
                        "-i",
                        &format!("color=c=black:s=160x90:r=2:d={duree}"),
                        "-filter_complex",
                        "[0:a][1:a][2:a][3:a]concat=n=4:v=0:a=1[a]",
                        "-map",
                        "4:v",
                        "-map",
                        "[a]",
                        "-c:v",
                        "libx264",
                        "-preset",
                        "ultrafast",
                        "-c:a",
                        "aac",
                        "-shortest",
                    ],
                );
                dest
            });
            (d, fichiers)
        })
        .1
}

const DEBUTS_INTRO: [f64; 4] = [3.0, 8.0, 1.0, 5.0];
const DEBUTS_GENERIQUE: [f64; 4] = [21.0, 24.0, 22.0, 20.0];

fn saison_avec_intro(e: &Env, saison: i64) {
    let dossier = medias().join("series/La Serie");
    for (n, source) in episodes_avec_intro().iter().take(3).enumerate() {
        std::fs::copy(source, dossier.join(format!("S0{saison}E0{}.mkv", n + 1))).unwrap();
    }
    let mut m = e.monde.lock().unwrap();
    m.episodes
        .extend((1..=3).map(|episode| (saison, episode, true)));
}

async fn env_intros() -> Option<Env> {
    env_avec(|c| {
        c.intro.min = 5.0;
        c.intro.trou = 1.5;
    })
    .await
}

async fn intros_admin(e: &Env) -> Value {
    let r = get(e, "admin", "/admin/intros").await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    sans_fuite(e, &r.texte(), "/admin/intros");
    r.json()
}

fn saison_de(liste: &Value, numero: i64) -> Value {
    liste["items"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["seasons"].as_array().unwrap().clone())
        .find(|s| s["number"] == numero)
        .unwrap_or_else(|| panic!("saison {numero} absente de {liste}"))
}

async fn serie_et_episodes(e: &Env, saison: i64) -> (String, Vec<String>) {
    let serie = id_de(e, "La Série").await;
    let l = get(
        e,
        "alice",
        &format!("/titles/{serie}/seasons/{saison}/episodes"),
    )
    .await
    .json();
    let episodes = l["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_str().unwrap().to_string())
        .collect();
    (serie, episodes)
}

async fn intro_lue(e: &Env, titre: &str) -> Value {
    segment_lu(e, titre, "intro").await
}

async fn generique_lu(e: &Env, titre: &str) -> Value {
    segment_lu(e, titre, "outro").await
}

async fn segment_lu(e: &Env, titre: &str, cle: &str) -> Value {
    let support = json!({"containers": ["mkv", "mp4"], "video": ["h264"], "audio": ["aac"]});
    let r = ouvrir(e, "alice", titre, json!({ "support": support })).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let v = r.json();
    assert!(v.as_object().unwrap().contains_key(cle), "{v}");
    let flux = v["stream_id"].as_str().unwrap();
    let f = appel(
        e,
        Some("alice"),
        "DELETE",
        &format!("/streams/{flux}"),
        None,
    )
    .await;
    assert_eq!(f.statut, StatusCode::NO_CONTENT);
    v[cle].clone()
}

fn generique_plausible(generique: &Value, episode: usize) {
    let (debut, fin) = (
        generique["debut"].as_f64().unwrap_or(-100.0),
        generique["fin"].as_f64().unwrap_or(-100.0),
    );
    let attendu = DEBUTS_GENERIQUE[episode];
    assert!(
        (debut - attendu).abs() <= 3.5 && fin - debut >= 5.0 && fin <= attendu + 9.5,
        "épisode {} : {generique}, attendu {attendu} à {}",
        episode + 1,
        attendu + 9.0
    );
}

fn intro_plausible(intro: &Value, episode: usize) {
    let (debut, fin) = (
        intro["debut"].as_f64().unwrap_or(-100.0),
        intro["fin"].as_f64().unwrap_or(-100.0),
    );
    let attendu = DEBUTS_INTRO[episode];
    assert!(
        (debut - attendu).abs() <= 3.5 && (fin - attendu - 12.0).abs() <= 3.5 && fin - debut >= 5.0,
        "épisode {} : {intro}, attendu {attendu} à {}",
        episode + 1,
        attendu + 12.0
    );
}

async fn compte(e: &Env, requete: &'static str) -> i64 {
    sqlx::query_scalar(requete)
        .fetch_one(e.state.pool())
        .await
        .unwrap()
}

#[tokio::test]
async fn intros_en_mode_manuel_file_et_administration() {
    let Some(e) = env_intros().await else { return };
    saison_avec_intro(&e, 3);
    synchro(&e).await;
    let (serie, episodes) = serie_et_episodes(&e, 3).await;
    assert_eq!(episodes.len(), 3);

    let l = intros_admin(&e).await;
    assert_eq!(
        (&l["mode"], &l["available"]),
        (&json!("manuel"), &json!(true))
    );
    assert_eq!(l["items"].as_array().unwrap().len(), 1);
    assert_eq!(l["items"][0]["id"], json!(serie));
    assert_eq!(l["items"][0]["title"], "La Série");
    for n in [1, 3] {
        let s = saison_de(&l, n);
        assert_eq!((&s["state"], &s["found"]), (&json!("jamais"), &json!(0)));
    }
    assert_eq!(saison_de(&l, 3)["episodes"], 3);
    crate::intros::traiter_file(&e.state).await;
    synchro(&e).await;
    assert_eq!(compte(&e, "SELECT count(*) FROM intros_saisons").await, 0);
    assert_eq!(compte(&e, "SELECT count(*) FROM empreintes").await, 0);
    assert_eq!(intro_lue(&e, &episodes[0]).await, Value::Null);

    for (corps, attendu) in [
        (json!({ "mode": "parfois" }), StatusCode::BAD_REQUEST),
        (json!({}), StatusCode::BAD_REQUEST),
        (json!({ "mode": "manuel" }), StatusCode::OK),
    ] {
        let r = appel(&e, Some("admin"), "PUT", "/admin/intros/mode", Some(corps)).await;
        assert_eq!(r.statut, attendu, "{}", r.texte());
    }
    let film = id_de(&e, "Film A").await;
    let inconnu = "00000000-0000-0000-0000-000000000001";
    for id in [film.as_str(), inconnu] {
        let chemin = format!("/admin/intros/titles/{id}/analyze");
        let r = appel(&e, Some("admin"), "POST", &chemin, Some(json!({}))).await;
        assert_eq!(r.statut, StatusCode::NOT_FOUND, "{chemin}");
        let chemin = format!("/admin/intros/titles/{id}");
        let r = appel(&e, Some("admin"), "DELETE", &chemin, None).await;
        assert_eq!(r.statut, StatusCode::NOT_FOUND, "{chemin}");
    }
    let analyser = format!("/admin/intros/titles/{serie}/analyze");
    let r = appel(
        &e,
        Some("admin"),
        "POST",
        &analyser,
        Some(json!({ "season": 0 })),
    )
    .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    let r = appel(&e, Some("alice"), "POST", &analyser, Some(json!({}))).await;
    assert_eq!(r.statut, StatusCode::UNAUTHORIZED);

    let r = appel(&e, Some("admin"), "POST", &analyser, Some(json!({}))).await;
    assert_eq!(r.statut, StatusCode::ACCEPTED, "{}", r.texte());
    assert_eq!(r.json()["queued"], 2);
    let l = intros_admin(&e).await;
    assert_eq!(saison_de(&l, 1)["state"], "en_file");
    assert_eq!(saison_de(&l, 3)["state"], "en_file");
    let r = appel(&e, Some("admin"), "POST", &analyser, Some(json!({}))).await;
    assert_eq!(r.json()["queued"], 0, "déjà en file");

    sqlx::query("UPDATE intros_saisons SET etat = 'en_cours' WHERE saison = 3")
        .execute(e.state.pool())
        .await
        .unwrap();
    assert_eq!(saison_de(&intros_admin(&e).await, 3)["state"], "en_cours");
    assert_eq!(crate::intros::reprendre(e.state.pool()).await.unwrap(), 1);
    assert_eq!(saison_de(&intros_admin(&e).await, 3)["state"], "en_file");

    crate::intros::traiter_file(&e.state).await;
    let l = intros_admin(&e).await;
    let s3 = saison_de(&l, 3);
    assert_eq!(
        (&s3["state"], &s3["found"], &s3["outros"]),
        (&json!("trouvee"), &json!(3), &json!(3)),
        "{l}"
    );
    assert!(s3["error"].is_null() && s3["updated_at"].is_string());
    let s1 = saison_de(&l, 1);
    assert_eq!(
        (&s1["state"], &s1["found"]),
        (&json!("rien"), &json!(0)),
        "{l}"
    );
    for (n, id) in episodes.iter().enumerate() {
        intro_plausible(&intro_lue(&e, id).await, n);
        generique_plausible(&generique_lu(&e, id).await, n);
    }
    let r = get(&e, "admin", &format!("/admin/intros/titles/{serie}")).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    sans_fuite(&e, &r.texte(), "/admin/intros/titles");
    let d = r.json();
    let saisons = d["seasons"].as_array().unwrap();
    assert_eq!(
        saisons
            .iter()
            .map(|s| s["number"].clone())
            .collect::<Vec<_>>(),
        [json!(1), json!(3)],
        "{d}"
    );
    let detail = saisons[1]["episodes"].as_array().unwrap();
    assert_eq!(detail.len(), 3, "{d}");
    for (n, ep) in detail.iter().enumerate() {
        assert_eq!(ep["number"], n as i64 + 1);
        assert_eq!(ep["id"], json!(episodes[n]));
        intro_plausible(&ep["intro"], n);
        generique_plausible(&ep["outro"], n);
    }
    assert!(saisons[0]["episodes"][0]["intro"].is_null());
    assert_eq!(
        get(&e, "alice", &format!("/admin/intros/titles/{serie}"))
            .await
            .statut,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        get(&e, "admin", &format!("/admin/intros/titles/{film}"))
            .await
            .statut,
        StatusCode::NOT_FOUND
    );
    assert_eq!(intro_lue(&e, &film).await, Value::Null);
    assert_eq!(generique_lu(&e, &film).await, Value::Null);
    let (_, premiere) = serie_et_episodes(&e, 1).await;
    assert_eq!(intro_lue(&e, &premiere[0]).await, Value::Null);

    crate::intros::traiter_file(&e.state).await;
    synchro(&e).await;
    assert_eq!(saison_de(&intros_admin(&e).await, 1)["state"], "rien");
    let empreintes: Vec<chrono::DateTime<chrono::Utc>> =
        sqlx::query_scalar("SELECT cree_le FROM empreintes ORDER BY fichier_id")
            .fetch_all(e.state.pool())
            .await
            .unwrap();
    assert!(empreintes.len() >= 3);
    let r = appel(
        &e,
        Some("admin"),
        "POST",
        &analyser,
        Some(json!({ "season": 3 })),
    )
    .await;
    assert_eq!(r.json()["queued"], 1, "réanalyse d'une saison");
    assert_eq!(saison_de(&intros_admin(&e).await, 3)["state"], "en_file");
    crate::intros::traiter_file(&e.state).await;
    assert_eq!(saison_de(&intros_admin(&e).await, 3)["state"], "trouvee");
    let apres: Vec<chrono::DateTime<chrono::Utc>> =
        sqlx::query_scalar("SELECT cree_le FROM empreintes ORDER BY fichier_id")
            .fetch_all(e.state.pool())
            .await
            .unwrap();
    assert_eq!(empreintes, apres, "empreintes gardées en base");

    let r = appel(
        &e,
        Some("admin"),
        "DELETE",
        &format!("/admin/intros/titles/{serie}"),
        None,
    )
    .await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT);
    let l = intros_admin(&e).await;
    let s3 = saison_de(&l, 3);
    assert_eq!((&s3["state"], &s3["found"]), (&json!("jamais"), &json!(0)));
    assert_eq!(compte(&e, "SELECT count(*) FROM empreintes").await, 0);
    assert_eq!(compte(&e, "SELECT count(*) FROM empreintes_fin").await, 0);
    assert_eq!(compte(&e, "SELECT count(*) FROM intros").await, 0);
    assert_eq!(compte(&e, "SELECT count(*) FROM generiques").await, 0);
    assert_eq!(intro_lue(&e, &episodes[0]).await, Value::Null);
    assert_eq!(generique_lu(&e, &episodes[0]).await, Value::Null);
}

#[tokio::test]
async fn generique_absent_estime_d_apres_la_saison() {
    let Some(e) = env_intros().await else { return };
    let dossier = medias().join("series/La Serie");
    let sources = episodes_avec_intro();
    for (n, source) in [0, 2, 3].into_iter().enumerate() {
        std::fs::copy(
            &sources[source],
            dossier.join(format!("S06E0{}.mkv", n + 1)),
        )
        .unwrap();
    }
    generer(
        &dossier.join("S06E04.mkv"),
        &[
            "-i",
            sources[1].to_str().unwrap(),
            "-af",
            "volume=0:enable='gte(t,24)'",
            "-c:v",
            "copy",
            "-c:a",
            "aac",
        ],
    );
    e.monde
        .lock()
        .unwrap()
        .episodes
        .extend((1..=4).map(|episode| (6, episode, true)));
    synchro(&e).await;
    let (serie, episodes) = serie_et_episodes(&e, 6).await;
    crate::intros::mettre_en_file(e.state.pool(), None, None, true)
        .await
        .unwrap();
    crate::intros::traiter_file(&e.state).await;
    let d = get(&e, "admin", &format!("/admin/intros/titles/{serie}"))
        .await
        .json();
    let detail = d["seasons"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["number"] == 6)
        .unwrap()["episodes"]
        .as_array()
        .unwrap()
        .clone();
    let estimes: Vec<bool> = detail
        .iter()
        .map(|ep| ep["outro_estimated"].as_bool().unwrap())
        .collect();
    assert_eq!(estimes, [false, false, false, true], "{d}");
    generique_plausible(&generique_lu(&e, &episodes[3]).await, 1);
}

#[tokio::test]
async fn intros_en_erreur_sans_chemin_ni_boucle() {
    let Some(e) = env_avec(|c| {
        c.intro.min = 5.0;
        c.ffmpeg = "/nexiste/pas/ffmpeg".into();
        c.intro.fpcalc = "/nexiste/pas/fpcalc".into();
    })
    .await
    else {
        return;
    };
    let r = appel(
        &e,
        Some("admin"),
        "PUT",
        "/admin/intros/mode",
        Some(json!({ "mode": "automatique" })),
    )
    .await;
    assert_eq!(r.statut, StatusCode::OK);
    synchro(&e).await;
    let l = intros_admin(&e).await;
    assert_eq!(
        (&l["mode"], &l["available"]),
        (&json!("automatique"), &json!(false))
    );
    assert_eq!(saison_de(&l, 1)["state"], "en_file");
    crate::intros::traiter_file(&e.state).await;
    let s = saison_de(&intros_admin(&e).await, 1);
    assert_eq!(s["state"], "erreur");
    assert!(s["error"].as_str().unwrap().contains("Chromaprint"), "{s}");
    synchro(&e).await;
    crate::intros::traiter_file(&e.state).await;
    let apres = saison_de(&intros_admin(&e).await, 1);
    assert_eq!(
        apres, s,
        "une saison en erreur n'est pas réanalysée en boucle"
    );
}

async fn etat_de_saison(e: &Env, saison: i32) -> Option<String> {
    sqlx::query_scalar("SELECT etat FROM intros_saisons WHERE saison = $1")
        .bind(saison)
        .fetch_optional(e.state.pool())
        .await
        .unwrap()
}

#[tokio::test]
async fn intros_en_mode_automatique_et_fichier_remplace() {
    let Some(e) = env_intros().await else { return };
    saison_avec_intro(&e, 4);
    let r = appel(
        &e,
        Some("admin"),
        "PUT",
        "/admin/intros/mode",
        Some(json!({ "mode": "automatique" })),
    )
    .await;
    assert_eq!(r.statut, StatusCode::OK);
    assert_eq!(compte(&e, "SELECT count(*) FROM intros_saisons").await, 0);
    let travailleur = tokio::spawn(crate::intros::travailleur(e.state.clone()));
    synchro(&e).await;
    let limite = Instant::now() + Duration::from_secs(60);
    while compte(
        &e,
        "SELECT count(*) FROM intros_saisons WHERE etat IN ('en_file', 'en_cours')",
    )
    .await
        > 0
        || etat_de_saison(&e, 4).await.is_none()
    {
        assert!(Instant::now() < limite, "saison jamais analysée seule");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    travailleur.abort();
    assert_eq!(etat_de_saison(&e, 4).await.as_deref(), Some("trouvee"));
    assert_eq!(etat_de_saison(&e, 1).await.as_deref(), Some("rien"));
    let (_, episodes) = serie_et_episodes(&e, 4).await;
    for (n, id) in episodes.iter().enumerate() {
        intro_plausible(&intro_lue(&e, id).await, n);
    }

    let photo = || async {
        let saisons: Vec<(i32, String, chrono::DateTime<chrono::Utc>)> =
            sqlx::query_as("SELECT saison, etat, maj FROM intros_saisons ORDER BY saison")
                .fetch_all(e.state.pool())
                .await
                .unwrap();
        let empreintes: Vec<chrono::DateTime<chrono::Utc>> =
            sqlx::query_scalar("SELECT cree_le FROM empreintes ORDER BY fichier_id")
                .fetch_all(e.state.pool())
                .await
                .unwrap();
        (saisons, empreintes)
    };
    let avant = photo().await;
    synchro(&e).await;
    crate::intros::traiter_file(&e.state).await;
    assert_eq!(photo().await, avant, "saison inchangée non retraitée");

    let remplace = medias().join("series/La Serie/S04E01.mkv");
    std::fs::copy(&episodes_avec_intro()[3], &remplace).unwrap();
    synchro(&e).await;
    assert_eq!(etat_de_saison(&e, 4).await.as_deref(), Some("en_file"));
    assert_eq!(etat_de_saison(&e, 1).await.as_deref(), Some("rien"));
    assert_eq!(
        intro_lue(&e, &episodes[0]).await,
        Value::Null,
        "bornes invalidées"
    );
    assert_eq!(generique_lu(&e, &episodes[0]).await, Value::Null);
    generique_plausible(&generique_lu(&e, &episodes[1]).await, 1);
    intro_plausible(&intro_lue(&e, &episodes[1]).await, 1);
    assert_eq!(
        compte(&e, "SELECT count(*) FROM empreintes e JOIN fichiers f ON f.id = e.fichier_id WHERE f.chemin LIKE '%S04%'").await,
        2
    );
    crate::intros::traiter_file(&e.state).await;
    assert_eq!(etat_de_saison(&e, 4).await.as_deref(), Some("trouvee"));
    intro_plausible(&intro_lue(&e, &episodes[0]).await, 3);
    intro_plausible(&intro_lue(&e, &episodes[2]).await, 2);
    generique_plausible(&generique_lu(&e, &episodes[0]).await, 3);
}

#[tokio::test]
async fn admin_pilote_radarr_et_sonarr() {
    let Some(e) = env().await else { return };
    assert_eq!(
        get(&e, "admin", "/admin/arr/lidarr/titles/4").await.statut,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        get(&e, "admin", "/admin/arr/radarr/titles/zero")
            .await
            .statut,
        StatusCode::BAD_REQUEST
    );
    let titres = get(&e, "admin", "/admin/arr/titles").await.json();
    let liste = titres["items"].as_array().unwrap();
    assert_eq!(liste.len(), 3, "{titres}");
    assert_eq!(
        (
            liste[0]["service"].clone(),
            liste[0]["id"].clone(),
            liste[0]["tmdb_id"].clone()
        ),
        (json!("radarr"), json!(RADARR_ID + 101), json!(101))
    );
    assert_eq!(
        (
            liste[2]["service"].clone(),
            liste[2]["seasons"][1]["monitored"].clone()
        ),
        (json!("sonarr"), json!(false))
    );

    assert_eq!(
        get(&e, "admin", "/admin/arr/radarr/releases").await.statut,
        StatusCode::BAD_REQUEST
    );
    let releases = get(
        &e,
        "admin",
        &format!("/admin/arr/radarr/releases?title={}", RADARR_ID + 101),
    )
    .await;
    assert_eq!(releases.statut, StatusCode::OK, "{}", releases.texte());
    let releases = releases.json();
    assert_eq!(
        (
            releases["items"][0]["guid"].clone(),
            releases["items"][0]["quality"].clone(),
            releases["items"][1]["approved"].clone(),
            releases["items"][1]["rejections"].clone()
        ),
        (
            json!("g-acceptee"),
            json!("Bluray-1080p"),
            json!(false),
            json!(["Hors profil"])
        )
    );
    for (corps, attendu) in [
        (json!({"guid": "g-acceptee"}), StatusCode::BAD_REQUEST),
        (
            json!({"guid": "g-acceptee", "indexer_id": 4}),
            StatusCode::NO_CONTENT,
        ),
    ] {
        let r = appel(
            &e,
            Some("admin"),
            "POST",
            "/admin/arr/radarr/releases",
            Some(corps),
        )
        .await;
        assert_eq!(r.statut, attendu, "{}", r.texte());
    }
    let envoi = e
        .radarr
        .requetes()
        .into_iter()
        .find(|r| r.methode == "POST" && r.chemin == "/api/v3/release")
        .unwrap();
    assert_eq!(envoi.json(), json!({"guid": "g-acceptee", "indexerId": 4}));

    for (service, corps, attendu) in [
        (
            "sonarr",
            json!({"title": SONARR_ID, "season": 2}),
            StatusCode::NO_CONTENT,
        ),
        (
            "sonarr",
            json!({"episodes": [41, 42]}),
            StatusCode::NO_CONTENT,
        ),
        (
            "radarr",
            json!({"title": 4, "season": 1}),
            StatusCode::BAD_REQUEST,
        ),
        ("radarr", json!({}), StatusCode::BAD_REQUEST),
    ] {
        let r = appel(
            &e,
            Some("admin"),
            "POST",
            &format!("/admin/arr/{service}/search"),
            Some(corps),
        )
        .await;
        assert_eq!(r.statut, attendu, "{service} {}", r.texte());
    }
    let commandes: Vec<Value> = e
        .sonarr
        .requetes()
        .iter()
        .filter(|r| r.chemin == "/api/v3/command")
        .map(|r| r.json())
        .collect();
    assert_eq!(
        commandes,
        vec![
            json!({"name": "SeasonSearch", "seriesId": SONARR_ID, "seasonNumber": 2}),
            json!({"name": "EpisodeSearch", "episodeIds": [41, 42]}),
        ]
    );

    let file = get(&e, "admin", "/admin/arr/queue").await.json();
    assert_eq!(
        (
            file["items"][0]["id"].clone(),
            file["items"][0]["progress"].clone(),
            file["items"][0]["state"].clone(),
            file["items"][0]["tmdb_id"].clone(),
            file["errors"][0]["service"].clone()
        ),
        (
            json!(55),
            json!(75.0),
            json!("downloading"),
            json!(101),
            json!("sonarr")
        )
    );
    assert!(!file.to_string().contains(e.radarr.url.as_str()));
    let r = appel(
        &e,
        Some("admin"),
        "DELETE",
        "/admin/arr/radarr/queue/55?blocklist=true&search=true",
        None,
    )
    .await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT);
    let retrait = e
        .radarr
        .requetes()
        .into_iter()
        .find(|r| r.methode == "DELETE")
        .unwrap();
    assert_eq!(
        (retrait.chemin.as_str(), retrait.query.as_str()),
        (
            "/api/v3/queue/55",
            "removeFromClient=true&blocklist=true&skipRedownload=false"
        )
    );

    let manquants = get(&e, "admin", "/admin/arr/missing").await.json();
    assert_eq!(
        (
            manquants["items"][0]["tmdb_id"].clone(),
            manquants["totals"]["radarr"].clone()
        ),
        (json!(103), json!(4))
    );
    assert_eq!(
        get(&e, "admin", "/admin/arr/history?title=4").await.statut,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        get(&e, "admin", "/admin/arr/history?service=radarr")
            .await
            .json()["items"],
        json!([])
    );

    e.monde
        .lock()
        .unwrap()
        .films
        .push(film_radarr(103, "Film C", None));
    let demande = appel(
        &e,
        Some("bob"),
        "POST",
        "/requests",
        Some(json!({"kind": "movie", "tmdb_id": 103})),
    )
    .await;
    assert_eq!(demande.statut, StatusCode::CREATED, "{}", demande.texte());
    let r = appel(
        &e,
        Some("admin"),
        "DELETE",
        &format!(
            "/admin/arr/radarr/titles/{}?files=true&reason=Doublon",
            RADARR_ID + 103
        ),
        None,
    )
    .await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT, "{}", r.texte());
    let suppression = e
        .radarr
        .requetes()
        .into_iter()
        .find(|r| r.methode == "DELETE" && r.chemin.starts_with("/api/v3/movie/"))
        .unwrap();
    assert_eq!(
        suppression.query,
        "deleteFiles=true&addImportExclusion=false"
    );
    let mienne = get(&e, "bob", "/requests/mine").await.json();
    assert_eq!(
        (
            mienne["items"][0]["state"].clone(),
            mienne["items"][0]["reason"].clone()
        ),
        (json!("refusee"), json!("Doublon"))
    );
}

#[tokio::test]
async fn badges_de_la_personne_avec_titres_et_saisons() {
    let Some(e) = env().await else { return };
    synchro(&e).await;
    let a = id_de(&e, "Film A").await;
    let serie = id_de(&e, "La Série").await;
    sqlx::query(
        "INSERT INTO regardes (sub, titre_id, regarde_le)
         SELECT 'sub-alice', id, '2026-03-01T20:00:00Z'::timestamptz FROM titres WHERE id = $1::uuid
         UNION ALL SELECT 'sub-alice', id, '2026-03-02T20:00:00Z'::timestamptz FROM titres WHERE serie_id = $2::uuid AND saison = 1",
    )
    .bind(&a)
    .bind(&serie)
    .execute(e.state.pool())
    .await
    .unwrap();
    let nouveaux = crate::badges::attribuer(e.state.pool(), None)
        .await
        .unwrap();
    assert_eq!(
        nouveaux
            .iter()
            .map(|b| (b.genre, b.saison))
            .collect::<Vec<_>>(),
        [
            (commun::evenements::GenreBadge::Film, None),
            (commun::evenements::GenreBadge::Saison, Some(1))
        ],
        "la saison 2, connue de TMDB et absente de la bibliothèque, manque à la série"
    );
    let r = get(&e, "alice", "/badges").await;
    assert_eq!(r.statut, StatusCode::OK);
    let items = r.json()["items"].as_array().unwrap().clone();
    assert_eq!(items.len(), 2);
    assert_eq!(
        (
            items[0]["kind"].clone(),
            items[0]["title_id"].clone(),
            items[0]["season"].clone(),
            items[0]["title"].clone(),
            items[0]["episodes"].clone(),
            items[0]["obtained_at"].clone()
        ),
        (
            json!("season"),
            json!(serie),
            json!(1),
            json!("La Série"),
            json!(2),
            json!("2026-03-02T20:00:00.000Z")
        )
    );
    assert_eq!(
        (
            items[1]["kind"].clone(),
            items[1]["title_id"].clone(),
            items[1]["season"].clone(),
            items[1]["episodes"].clone()
        ),
        (json!("movie"), json!(a), json!(null), json!(null))
    );
    sans_fuite(&e, &r.texte(), "/badges");
    assert_eq!(get(&e, "bob", "/badges").await.json(), json!({"items": []}));

    let service = [("authorization", "Bearer jeton-service-estompe")];
    let interne = |chemin: String| {
        let e = &e;
        async move { appel_avec(e, None, "GET", &chemin, None, &service).await }
    };
    let r = interne(format!("/internal/badges/season:{serie}:1?sub=sub-alice")).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(r.json(), items[0]);
    let r = interne(format!("/internal/badges/movie:{a}?sub=sub-alice")).await;
    assert_eq!(r.json()["kind"], "movie");
    for (chemin, statut) in [
        (
            format!("/internal/badges/season:{serie}:1?sub=sub-bob"),
            StatusCode::NOT_FOUND,
        ),
        (
            format!("/internal/badges/series:{serie}?sub=sub-alice"),
            StatusCode::NOT_FOUND,
        ),
        (
            format!("/internal/badges/season:{serie}:2?sub=sub-alice"),
            StatusCode::NOT_FOUND,
        ),
        (
            "/internal/badges/movie:x?sub=sub-alice".to_string(),
            StatusCode::NOT_FOUND,
        ),
        (
            format!("/internal/badges/movie:{a}"),
            StatusCode::BAD_REQUEST,
        ),
    ] {
        assert_eq!(interne(chemin.clone()).await.statut, statut, "{chemin}");
    }
    let r = appel_avec(
        &e,
        None,
        "GET",
        &format!("/internal/badges/movie:{a}?sub=sub-alice"),
        None,
        &[("authorization", "Bearer faux")],
    )
    .await;
    assert_eq!(r.statut, StatusCode::UNAUTHORIZED);
    let r = get(
        &e,
        "alice",
        &format!("/internal/badges/movie:{a}?sub=sub-alice"),
    )
    .await;
    assert_ne!(r.statut, StatusCode::OK);
}

#[tokio::test]
async fn telechargement_du_fichier_original_signe() {
    let Some(e) = env().await else { return };
    synchro(&e).await;
    let a = id_de(&e, "Film A").await;
    let chemin = format!("/titles/{a}/download");
    for qui in ["alice", "carole"] {
        let r = appel(&e, Some(qui), "POST", &chemin, None).await;
        assert_eq!(r.statut, StatusCode::FORBIDDEN, "{qui}");
    }
    let inconnu = "00000000-0000-0000-0000-000000000009";
    let r = appel(
        &e,
        Some("dora"),
        "POST",
        &format!("/titles/{inconnu}/download"),
        None,
    )
    .await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);

    let source: String = sqlx::query_scalar(
        "SELECT chemin FROM fichiers WHERE titre_id = $1::uuid ORDER BY taille DESC LIMIT 1",
    )
    .bind(&a)
    .fetch_one(e.state.pool())
    .await
    .unwrap();
    let octets = std::fs::read(&source).unwrap();
    let r = appel(&e, Some("dora"), "POST", &chemin, None).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    sans_fuite(&e, &r.texte(), "download");
    let v = r.json();
    assert_eq!(v["name"], "Film A (2020).mp4");
    assert_eq!(v["size"].as_u64().unwrap(), octets.len() as u64);
    let url = v["url"].as_str().unwrap().to_string();
    assert!(url.starts_with("/download/"));

    let tout = appel(&e, None, "GET", &url, None).await;
    assert_eq!(tout.statut, StatusCode::OK);
    assert_eq!(tout.entetes["content-type"], "application/octet-stream");
    assert_eq!(
        tout.entetes["content-disposition"],
        "attachment; filename=\"Film A (2020).mp4\"; filename*=UTF-8''Film%20A%20%282020%29.mp4"
    );
    assert_eq!(
        tout.corps, octets,
        "fichier servi tel quel, sans réencodage"
    );
    let suite = appel_avec(&e, None, "GET", &url, None, &[("range", "bytes=100-")]).await;
    assert_eq!(suite.statut, StatusCode::PARTIAL_CONTENT);
    assert_eq!(suite.corps, octets[100..]);
    assert_eq!(
        appel(&e, Some("bob"), "GET", &url, None).await.statut,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        appel(&e, None, "GET", &format!("{url}x"), None)
            .await
            .statut,
        StatusCode::UNAUTHORIZED
    );
    for ancienne in ["/downloads/renew", &format!("/downloads/{inconnu}")] {
        let r = appel(&e, Some("dora"), "POST", ancienne, Some(json!({}))).await;
        assert!(
            matches!(
                r.statut,
                StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED
            ),
            "{ancienne} : {}",
            r.statut
        );
    }
}

async fn activite_de(e: &Env, sub: &str) -> Value {
    let limite = Instant::now() + Duration::from_secs(20);
    loop {
        let r = get(e, "admin", "/admin/activity/users").await;
        assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
        if let Some(u) = r.json()["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|u| u["sub"] == sub)
        {
            return u.clone();
        }
        assert!(Instant::now() < limite, "{sub} absent de l'activité");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test]
async fn activite_lectures_transcodages_telechargements_et_systeme() {
    let Some(e) = env_avec(|c| c.max_transcodages = 2).await else {
        return;
    };
    synchro(&e).await;
    let a = id_de(&e, "Film A").await;

    let alice = ouvrir(&e, "alice", &a, json!({"quality": "480p"})).await;
    assert_eq!(alice.statut, StatusCode::OK, "{}", alice.texte());
    let alice = alice.json();
    let flux = alice["stream_id"].as_str().unwrap().to_string();
    let url = alice["url"].as_str().unwrap().to_string();
    let directe = ouvrir(&e, "bob", &a, json!({"support": navigateur()})).await;
    assert_eq!(directe.json()["mode"], "direct");

    let u = activite_de(&e, "sub-alice").await;
    assert_eq!(
        (u["name"].clone(), u["active"].clone()),
        (json!("alice"), json!(true))
    );
    assert_eq!(u["streams"], 1);
    let limite = Instant::now() + Duration::from_secs(20);
    while activite_de(&e, "sub-alice").await["playbacks"] != 1 {
        assert!(Instant::now() < limite, "lecture non comptée");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    let r = get(&e, "admin", "/admin/activity/tasks").await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    sans_fuite(&e, &r.texte(), "activité");
    assert!(!r.texte().contains("/tmp"), "{}", r.texte());
    let v = r.json();
    let lectures = v["streams"].as_array().unwrap();
    assert_eq!(lectures.len(), 2, "{v}");
    let de_alice = lectures.iter().find(|s| s["id"] == json!(flux)).unwrap();
    assert_eq!(
        de_alice["user"],
        json!({"sub": "sub-alice", "name": "alice"})
    );
    assert_eq!(de_alice["title"], json!({"id": a, "name": "Film A"}));
    assert_eq!(de_alice["mode"], "hls");
    let de_bob = lectures
        .iter()
        .find(|s| s["user"]["sub"] == "sub-bob")
        .unwrap();
    assert_eq!(
        (de_bob["mode"].clone(), de_bob["transcode"].clone()),
        (json!("direct"), Value::Null)
    );
    let transcodages = v["transcodes"].as_array().unwrap();
    assert_eq!(transcodages.len(), 1, "{v}");
    let t = &transcodages[0];
    assert_eq!(t["id"], de_alice["transcode"]);
    assert_eq!(t["title"]["name"], "Film A");
    assert_eq!(t["height"], 480);
    assert_eq!(t["viewers"], json!([{"sub": "sub-alice", "name": "alice"}]));
    assert!(t["description"].as_str().unwrap().contains("480p"), "{t}");
    assert_eq!(v["limits"]["transcodes"], 2);

    let r = get(&e, "admin", "/admin/activity/system").await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    sans_fuite(&e, &r.texte(), "système");
    let s = r.json();
    assert!(s["cpu"]["cores"].as_u64().unwrap() >= 1, "{s}");
    assert!(s["memory"]["total"].as_u64().unwrap() > 0, "{s}");
    let disques: Vec<&str> = s["disks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["name"].as_str().unwrap())
        .collect();
    assert_eq!(disques, ["medias", "transcoding"]);
    assert!(s["disks"][0]["total"].as_u64().unwrap() > 0, "{s}");

    let rang = t["id"].as_u64().unwrap();
    let chemin = format!("/admin/activity/transcodes/{rang}");
    assert_eq!(
        appel(&e, Some("alice"), "DELETE", &chemin, None)
            .await
            .statut,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        appel(&e, Some("admin"), "DELETE", &chemin, None)
            .await
            .statut,
        StatusCode::NO_CONTENT
    );
    assert_eq!(e.state.transcodeur().nombre(), 0);
    assert!(!e.state.flux().existe(&flux));
    assert_eq!(
        appel(&e, None, "GET", &url, None).await.statut,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        appel(&e, Some("admin"), "DELETE", &chemin, None)
            .await
            .statut,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        appel(
            &e,
            Some("admin"),
            "DELETE",
            "/admin/activity/transcodes/abc",
            None
        )
        .await
        .statut,
        StatusCode::NOT_FOUND
    );

    let r = appel(
        &e,
        Some("dora"),
        "POST",
        &format!("/titles/{a}/download"),
        None,
    )
    .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let taille = r.json()["size"].as_i64().unwrap();
    let v = get(&e, "admin", "/admin/activity/tasks").await.json();
    assert!(v.get("preparations").is_none(), "{v}");
    assert_eq!(
        appel(
            &e,
            Some("admin"),
            "DELETE",
            "/admin/activity/preparations/00000000-0000-0000-0000-000000000001",
            None
        )
        .await
        .statut,
        StatusCode::NOT_FOUND
    );

    let h = get(&e, "admin", "/admin/activity/history?user=sub-dora")
        .await
        .json();
    let items = h["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "{h}");
    assert_eq!(
        (
            items[0]["title"].clone(),
            items[0]["size"].clone(),
            items[0]["user"]["name"].clone()
        ),
        (
            json!({"id": a, "name": "Film A"}),
            json!(taille),
            json!("dora")
        )
    );
    assert_eq!(
        get(&e, "admin", "/admin/activity/history?user=sub-alice")
            .await
            .json()["items"],
        json!([])
    );
    assert_eq!(
        get(&e, "admin", "/admin/activity/history?limit=0")
            .await
            .statut,
        StatusCode::BAD_REQUEST
    );
    let limite = Instant::now() + Duration::from_secs(20);
    while activite_de(&e, "sub-dora").await["downloads"] != 1 {
        assert!(Instant::now() < limite, "téléchargement non compté");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    sqlx::query(
        "UPDATE activite SET derniere_le = now() - interval '91 days' WHERE sub = 'sub-bob'",
    )
    .execute(e.state.pool())
    .await
    .unwrap();
    crate::activite::menage(&e.state).await;
    let subs: Vec<Value> = get(&e, "admin", "/admin/activity/users").await.json()["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| u["sub"].clone())
        .collect();
    assert!(!subs.contains(&json!("sub-bob")), "{subs:?}");
    assert!(subs.contains(&json!("sub-alice")));
    sqlx::query("UPDATE telechargements SET demande_le = now() - interval '91 days'")
        .execute(e.state.pool())
        .await
        .unwrap();
    crate::activite::menage(&e.state).await;
    assert_eq!(
        get(&e, "admin", "/admin/activity/history").await.json()["items"],
        json!([])
    );
}

fn progres_de(e: &Env, qui: &'static str, id: &str, position: f64) -> impl Future<Output = Rep> {
    let (app, chemin) = (e.app.clone(), format!("/titles/{id}/progress"));
    async move {
        let corps = json!({"position": position, "duration": 4.0}).to_string();
        let r = Request::builder()
            .method("PUT")
            .uri(chemin)
            .header("authorization", format!("Bearer {qui}"))
            .header("content-type", "application/json");
        requete(&app, r.body(Body::from(corps)).unwrap()).await
    }
}

#[tokio::test]
async fn fichier_double_sert_ses_deux_episodes() {
    let Some(e) = env().await else { return };
    {
        let mut m = e.monde.lock().unwrap();
        m.episodes = vec![(1, 1, true), (1, 2, true), (2, 1, true)];
        m.dans_le_fichier_precedent = vec![(1, 2)];
    }
    std::fs::copy(
        medias().join("series/La Serie/S01E02.mkv"),
        medias().join("series/La Serie/S02E01.mkv"),
    )
    .unwrap();
    synchro(&e).await;
    let (serie, episodes) = serie_et_episodes(&e, 1).await;
    let (_, saison2) = serie_et_episodes(&e, 2).await;
    let lire = || async {
        get(&e, "alice", &format!("/titles/{serie}/seasons/1/episodes"))
            .await
            .json()["items"]
            .clone()
    };
    for episode in lire().await.as_array().unwrap() {
        assert_eq!(episode["available"], true, "{episode}");
        assert_eq!(episode["duration"].as_f64().map(f64::round), Some(4.0));
        assert!(episode["file_id"].is_string());
        assert_eq!(episode["file_id"], lire().await[0]["file_id"]);
    }
    assert_eq!(
        compte(
            &e,
            "SELECT count(*) FROM fichiers WHERE chemin LIKE '%S01%'"
        )
        .await,
        1
    );
    let suite = appel_avec(
        &e,
        None,
        "GET",
        &format!("/internal/titles/{}?sub=sub-alice", episodes[0]),
        None,
        &[("authorization", "Bearer jeton-service-estompe")],
    )
    .await
    .json();
    assert_eq!(suite["next"].as_array().unwrap().len(), 1, "{suite}");
    assert_eq!(suite["next"][0]["id"], json!(saison2[0]));

    sqlx::query("INSERT INTO progression (sub, titre_id, position, duree, secondes_vues) VALUES ('sub-alice', $1::uuid, 1, 4, 4)")
        .bind(&episodes[0])
        .execute(e.state.pool())
        .await
        .unwrap();
    assert_eq!(
        progres_de(&e, "alice", &episodes[0], 2.0).await.statut,
        StatusCode::NO_CONTENT
    );
    assert_eq!(lire().await[1]["progress"], Value::Null);
    progres_de(&e, "alice", &episodes[0], 4.0).await;
    for episode in lire().await.as_array().unwrap() {
        assert_eq!(episode["progress"]["seen"], true, "{episode}");
    }
    assert_eq!(get(&e, "alice", "/history").await.json()["total"], 2);
    let reprise = get(&e, "alice", "/continue").await.json();
    assert_eq!(reprise["items"].as_array().unwrap().len(), 1, "{reprise}");
    assert_eq!(reprise["items"][0]["id"], json!(saison2[0]));
    let badges = get(&e, "alice", "/badges").await.json();
    assert_eq!(badges["items"][0]["kind"], "season", "{badges}");
    assert_eq!(badges["items"][0]["season"], 1);
    assert_eq!(
        badges["items"][0]["duration"].as_f64().map(f64::round),
        Some(4.0)
    );

    sqlx::query("UPDATE fichiers SET titre_id = $1::uuid WHERE chemin LIKE '%S01E01%'")
        .bind(&episodes[1])
        .execute(e.state.pool())
        .await
        .unwrap();
    synchro(&e).await;
    assert!(
        lire()
            .await
            .as_array()
            .unwrap()
            .iter()
            .all(|x| x["available"] == true)
    );
    e.monde.lock().unwrap().episodes = vec![(2, 1, true)];
    synchro(&e).await;
    assert!(
        lire()
            .await
            .as_array()
            .unwrap()
            .iter()
            .all(|x| x["available"] == false)
    );
}

#[tokio::test]
async fn intros_d_un_fichier_double_lie_apres_coup() {
    let Some(e) = env_intros().await else { return };
    let dossier = medias().join("series/La Serie");
    for (n, source) in [(1, 0), (3, 1), (4, 2)] {
        std::fs::copy(
            &episodes_avec_intro()[source],
            dossier.join(format!("S05E0{n}.mkv")),
        )
        .unwrap();
    }
    let presents = |liste: &[i64]| liste.iter().map(|n| (5, *n, true)).collect::<Vec<_>>();
    e.monde.lock().unwrap().episodes = presents(&[1, 3, 4]);
    synchro(&e).await;
    crate::intros::mettre_en_file(e.state.pool(), None, None, true)
        .await
        .unwrap();
    crate::intros::traiter_file(&e.state).await;
    assert_eq!(etat_de_saison(&e, 5).await.as_deref(), Some("trouvee"));
    {
        let mut m = e.monde.lock().unwrap();
        m.episodes = presents(&[1, 2, 3, 4]);
        m.dans_le_fichier_precedent = vec![(5, 2)];
    }
    synchro(&e).await;
    assert_eq!(
        etat_de_saison(&e, 5).await.as_deref(),
        Some("trouvee"),
        "mêmes fichiers : rien à comparer de nouveau"
    );
    let bornes = "SELECT count(*) FROM intros i JOIN generiques g USING (titre_id)";
    assert_eq!(compte(&e, bornes).await, 4);
    crate::intros::mettre_en_file(e.state.pool(), None, None, true)
        .await
        .unwrap();
    crate::intros::traiter_file(&e.state).await;
    assert_eq!(compte(&e, bornes).await, 4);
    let (_, episodes) = serie_et_episodes(&e, 5).await;
    for (id, source) in episodes.iter().zip([0, 0, 1, 2]) {
        intro_plausible(&intro_lue(&e, id).await, source);
        generique_plausible(&generique_lu(&e, id).await, source);
    }
}

fn autre_etat(e: &Env, ffprobe: &Path) -> AppState {
    let mut cfg = e.state.config().clone();
    cfg.ffprobe = ffprobe.to_string_lossy().into_owned();
    AppState::new(cfg, e.state.pool().clone())
}

#[tokio::test]
async fn sous_titres_image_comptes_apres_une_nouvelle_analyse() {
    use std::os::unix::fs::PermissionsExt;
    let Some(e) = env().await else { return };
    synchro(&e).await;
    let film = id_de(&e, "Film A").await;
    let nombre = || async {
        get(&e, "alice", &format!("/titles/{film}")).await.json()["image_subtitles"].clone()
    };
    assert_eq!(nombre().await, json!(0));
    sqlx::query("UPDATE fichiers SET infos = infos - 'sous_titres_image'")
        .execute(e.state.pool())
        .await
        .unwrap();
    sqlx::query("INSERT INTO empreintes (fichier_id, taille, modifie_le, points) SELECT id, taille, modifie_le, '' FROM fichiers")
        .execute(e.state.pool())
        .await
        .unwrap();
    assert_eq!(nombre().await, Value::Null);
    let d = tempfile::tempdir().unwrap();
    crate::catalogue::synchroniser(&autre_etat(&e, &d.path().join("absent"))).await;
    assert_eq!(nombre().await, Value::Null, "analyse gardée après un échec");
    assert_eq!(get(&e, "alice", "/library").await.json()["total"], 2);
    let faux = d.path().join("ffprobe");
    let sortie = json!({
        "format": {"format_name": "mov,mp4", "duration": "8"},
        "streams": [
            {"index": 0, "codec_type": "video", "codec_name": "h264", "width": 1280, "height": 720},
            {"index": 1, "codec_type": "audio", "codec_name": "aac"},
            {"index": 2, "codec_type": "subtitle", "codec_name": "hdmv_pgs_subtitle", "tags": {"language": "fre"}},
            {"index": 3, "codec_type": "subtitle", "codec_name": "dvb_subtitle"}
        ]
    });
    std::fs::write(&faux, format!("#!/bin/sh\ncat <<'FIN'\n{sortie}\nFIN\n")).unwrap();
    std::fs::set_permissions(&faux, std::fs::Permissions::from_mode(0o755)).unwrap();
    crate::catalogue::synchroniser(&autre_etat(&e, &faux)).await;
    assert_eq!(nombre().await, json!(2));
    let r = ouvrir(&e, "alice", &film, json!({ "support": navigateur() })).await;
    assert_eq!(r.json()["image_subtitles"], json!(2), "{}", r.texte());
    assert_eq!(
        compte(&e, "SELECT count(*) FROM empreintes").await,
        compte(&e, "SELECT count(*) FROM fichiers").await,
        "les empreintes audio restent"
    );
}

#[tokio::test]
async fn sous_titres_voisins_suivis_sans_nouvelle_analyse() {
    let Some(e) = env().await else { return };
    let dossier = medias().join("films/Film S");
    std::fs::create_dir_all(&dossier).unwrap();
    std::fs::copy(
        medias().join("films/Film A (2020)/Film.A.mp4"),
        dossier.join("Film.S.mp4"),
    )
    .unwrap();
    e.monde.lock().unwrap().films = vec![film_radarr(
        104,
        "Film S",
        Some("/movies/Film S/Film.S.mp4"),
    )];
    synchro(&e).await;
    let film = id_de(&e, "Film S").await;
    let sans_ffprobe = autre_etat(&e, Path::new("/absent/ffprobe"));
    let pistes = || async {
        crate::catalogue::synchroniser(&sans_ffprobe).await;
        get(&e, "alice", &format!("/titles/{film}")).await.json()["subtitles"]
            .as_array()
            .unwrap()
            .len()
    };
    let fichier: uuid::Uuid =
        sqlx::query_scalar("SELECT id FROM fichiers WHERE chemin LIKE '%Film.S.mp4'")
            .fetch_one(e.state.pool())
            .await
            .unwrap();
    let texte = || async {
        crate::lecture::vtt_de(&e.state, fichier, 0)
            .await
            .unwrap_or_else(|r| panic!("sous-titre refusé : {}", r.status()))
    };
    assert_eq!(pistes().await, 0);
    let srt = dossier.join("Film.S.fr.srt");
    let cue = |t: &str| format!("1\n00:00:01,000 --> 00:00:02,000\n{t}\n");
    std::fs::write(&srt, cue("Premier")).unwrap();
    assert_eq!(pistes().await, 1);
    assert!(texte().await.contains("Premier"));
    assert_eq!(pistes().await, 1);
    assert_eq!(compte(&e, "SELECT count(*) FROM sous_titres").await, 1);
    std::fs::write(&srt, cue("Second texte")).unwrap();
    assert_eq!(pistes().await, 1);
    assert!(texte().await.contains("Second texte"));
    std::fs::remove_file(&srt).unwrap();
    assert_eq!(pistes().await, 0);
    assert_eq!(compte(&e, "SELECT count(*) FROM sous_titres").await, 0);
}

#[tokio::test]
async fn series_illisibles_ou_sans_tmdb_n_arretent_pas_la_passe() {
    let Some(e) = env().await else { return };
    e.monde.lock().unwrap().autres_series = vec![
        json!({"id": 5, "tmdbId": 205, "title": "En Panne", "year": 2021}),
        json!({"id": 6, "title": "Sans Fiche", "year": 2021}),
    ];
    e.monde.lock().unwrap().series_en_panne = vec![5];
    synchro(&e).await;
    id_de(&e, "La Série").await;
    let erreur = || async {
        get(&e, "admin", "/admin/status").await.json()["sync"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["source"] == "sonarr")
            .unwrap()["error"]
            .clone()
    };
    let lue = erreur().await;
    assert!(
        lue.as_str()
            .is_some_and(|m| m.contains("En Panne (HTTP 500)")),
        "{lue}"
    );
    let ecartees = || async {
        get(&e, "admin", "/admin/rejected").await.json()["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["reason"] == "serie_sans_tmdb")
            .map(|f| f["name"].clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(ecartees().await, [json!("Sans Fiche")]);

    sqlx::query(
        "WITH s AS (INSERT INTO titres (genre, tmdb_id, titre, sonarr_id) VALUES ('serie', 206, 'Vidée', 7) RETURNING id),
              e AS (INSERT INTO titres (genre, tmdb_id, titre, serie_id, saison, episode)
                    SELECT 'episode', 206, 'Vidé', id, 1, 1 FROM s RETURNING id)
         INSERT INTO fichiers (titre_id, chemin, taille, infos, vu_le) SELECT id, '/vide.mkv', 1, '{}', now() - interval '1 hour' FROM e",
    )
    .execute(e.state.pool())
    .await
    .unwrap();
    {
        let mut m = e.monde.lock().unwrap();
        m.autres_series = vec![json!({"id": 7, "tmdbId": 206, "title": "Vidée", "year": 2021})];
        m.series_en_panne = vec![SONARR_ID];
    }
    synchro(&e).await;
    id_de(&e, "La Série").await;
    assert_eq!(
        compte(
            &e,
            "SELECT count(*) FROM fichiers WHERE chemin LIKE '%La Serie%'"
        )
        .await,
        2,
        "rien n'est retiré d'une série non lue"
    );
    assert_eq!(
        compte(
            &e,
            "SELECT count(*) FROM fichiers WHERE chemin = '/vide.mkv'"
        )
        .await,
        0,
        "une série lue est bien purgée"
    );
    assert!(ecartees().await.is_empty());
    e.monde.lock().unwrap().series_en_panne.clear();
    synchro(&e).await;
    assert_eq!(erreur().await, Value::Null);
}

#[tokio::test]
async fn images_inutiles_effacees_par_le_menage() {
    let Some(e) = env().await else { return };
    synchro(&e).await;
    sqlx::query(
        "INSERT INTO images (cle, mime, octets, lu_le)
         SELECT cle, 'image/jpeg', '', now() - make_interval(days => jours) FROM (VALUES
           ('342/orpheline.jpg', 31), ('342/recente.jpg', 29), ('342/demandee.jpg', 31), ('1280/f101.jpg', 31)) v(cle, jours)",
    )
    .execute(e.state.pool())
    .await
    .unwrap();
    sqlx::query("INSERT INTO demandes (genre, tmdb_id, titre, affiche) VALUES ('film', 9, 'Voulu', '/demandee.jpg')")
        .execute(e.state.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE images SET lu_le = now() - interval '31 days' WHERE cle = '342/a101.jpg'")
        .execute(e.state.pool())
        .await
        .unwrap();
    crate::activite::menage(&e.state).await;
    let restantes: Vec<String> =
        sqlx::query_scalar("SELECT cle FROM images ORDER BY cle COLLATE \"C\"")
            .fetch_all(e.state.pool())
            .await
            .unwrap();
    for (cle, gardee) in [
        ("342/orpheline.jpg", false),
        ("342/recente.jpg", true),
        ("342/demandee.jpg", true),
        ("1280/f101.jpg", true),
        ("342/a101.jpg", true),
    ] {
        assert_eq!(
            restantes.iter().any(|c| c == cle),
            gardee,
            "{cle} : {restantes:?}"
        );
    }
    let film = id_de(&e, "Film A").await;
    get(&e, "alice", &format!("/titles/{film}/image")).await;
    assert_eq!(
        compte(&e, "SELECT count(*) FROM images WHERE cle = '342/a101.jpg' AND lu_le > now() - interval '1 hour'").await,
        1
    );
}
