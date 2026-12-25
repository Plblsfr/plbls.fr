use axum::{
    body::Body,
    extract::{Path, State},
    http::StatusCode,
    response::Response,
    routing::{get, post, put},
};
use serde_json::{Map, Value, json};
use sqlx::{PgPool, Row, postgres::PgRow};
use utoipa::openapi::HttpMethod;
use utoipa_axum::router::OpenApiRouter;

use crate::{
    administration::{Admin, journaliser},
    api::ActiveUser,
    http::{champ, decode, write_err, write_json},
    openapi,
    servers::{bd, horodatage, mauvais, non_trouve, pool, rfc3339, sans_contenu, uuid_valide},
    state::AppState,
};

pub const EVENEMENT: &str = "changelog.published";
const VERSION_MAX: usize = 32;
const TITRE_MAX: usize = 120;
const INTRO_MAX: usize = 1000;
const AVERTISSEMENT_MAX: usize = 300;
const UNE_MAX: usize = 3;
const LIGNE_MAX: usize = 500;
const LIGNES_MAX: usize = 30;
const PUBLIEES_MAX: i64 = 200;
const LISTES: [&str; 3] = ["new", "improvements", "fixes"];
const STYLES: [&str; 2] = ["standard", "majeure"];
const CHIFFRE_MAX: usize = 12;
const ILLUSTRATION_MAX: usize = 60_000;
const ETAPES_MAX: usize = 4;
const ETAPE_TITRE_MAX: usize = 80;
const ETAPE_TEXTE_MAX: usize = 300;

type Reponse = Result<Response, Response>;

pub fn router() -> OpenApiRouter<AppState> {
    let mut routeur = OpenApiRouter::new()
        .route("/changelog", get(publiees))
        .route("/changelog/seen", post(vues))
        .route("/admin/changelog", get(toutes).post(creer))
        .route("/admin/changelog/{id}", put(modifier).delete(supprimer));
    for (methode, chemin, tag, resume, reponses) in DOC {
        let op = openapi::operation(tag, resume, reponses, chemin);
        routeur = openapi::documenter(routeur, chemin, methode.clone(), op);
    }
    routeur
}

type Doc = (
    HttpMethod,
    &'static str,
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

const NON_AUTH: (&str, &str) = ("401", "unauthorized");
const INTERDIT: (&str, &str) = ("403", "forbidden");
const INTROUVABLE: (&str, &str) = ("404", "not_found");
const INVALIDE: (&str, &str) = (
    "400",
    "bad_request / invalid_version / invalid_title / invalid_intro / invalid_warning / invalid_items / invalid_highlights / invalid_style / invalid_big_number / invalid_illustration / invalid_welcome / empty_entry",
);

const DOC: &[Doc] = &[
    (
        HttpMethod::Get,
        "/changelog",
        "compte",
        "Notes de version publiées, de la plus récente à la plus ancienne (200 au plus), et nombre de notes publiées depuis la dernière lecture",
        &[("200", "ok — {entries, unread, seen_at}"), NON_AUTH],
    ),
    (
        HttpMethod::Post,
        "/changelog/seen",
        "compte",
        "Marque toutes les notes publiées comme lues pour le compte",
        &[("204", "ok"), NON_AUTH],
    ),
    (
        HttpMethod::Get,
        "/admin/changelog",
        "administration",
        "Toutes les notes de version, brouillons compris, de la plus récente à la plus ancienne. Permission `estompe:admin.changelog`",
        &[("200", "ok"), NON_AUTH, INTERDIT],
    ),
    (
        HttpMethod::Post,
        "/admin/changelog",
        "administration",
        "Crée une note de version (brouillon, ou publiée si `published`). Journalisé. Permission `estompe:admin.changelog`",
        &[("201", "ok"), INVALIDE, NON_AUTH, INTERDIT],
    ),
    (
        HttpMethod::Put,
        "/admin/changelog/{id}",
        "administration",
        "Modifie une note de version ; `published` la publie (date de première publication gardée) ou la repasse en brouillon. Journalisé. Permission `estompe:admin.changelog`",
        &[("200", "ok"), INVALIDE, NON_AUTH, INTERDIT, INTROUVABLE],
    ),
    (
        HttpMethod::Delete,
        "/admin/changelog/{id}",
        "administration",
        "Supprime une note de version. Journalisé. Permission `estompe:admin.changelog`",
        &[("204", "ok"), NON_AUTH, INTERDIT, INTROUVABLE],
    ),
];

#[derive(Debug, PartialEq)]
struct Note {
    version: String,
    title: String,
    intro: String,
    warning: String,
    highlights: Vec<String>,
    listes: [Vec<String>; 3],
    style: String,
    big_number: String,
    illustration: String,
    welcome: Vec<(String, String)>,
    published: bool,
}

fn refus(code: &str, message: &str) -> Response {
    write_err(StatusCode::BAD_REQUEST, code, message)
}

fn texte(
    objet: &Map<String, Value>,
    nom: &str,
    max: usize,
    code: &str,
) -> Result<String, Response> {
    let s = match champ(objet, nom) {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.trim().to_string(),
        Some(_) => return Err(mauvais()),
    };
    if s.chars().count() > max || s.chars().any(|c| c.is_control() && c != '\n') {
        return Err(refus(code, &format!("{nom} : {max} caractères au plus")));
    }
    Ok(s)
}

fn liste(objet: &Map<String, Value>, nom: &str) -> Result<Vec<String>, Response> {
    let brut = match champ(objet, nom) {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(a)) => a,
        Some(_) => return Err(mauvais()),
    };
    let mut l = Vec::new();
    for v in brut {
        let Value::String(s) = v else {
            return Err(mauvais());
        };
        let s = s.trim();
        if s.is_empty() {
            continue;
        }
        if s.chars().count() > LIGNE_MAX || s.chars().any(char::is_control) {
            return Err(refus(
                "invalid_items",
                &format!("une ligne : {LIGNE_MAX} caractères au plus, sans retour à la ligne"),
            ));
        }
        l.push(s.to_string());
    }
    if l.len() > LIGNES_MAX {
        return Err(refus(
            "invalid_items",
            &format!("{LIGNES_MAX} lignes au plus par rubrique"),
        ));
    }
    Ok(l)
}

fn lire_note(objet: &Map<String, Value>) -> Result<Note, Response> {
    let version = texte(objet, "version", VERSION_MAX, "invalid_version")?;
    if version.contains('\n') {
        return Err(refus("invalid_version", "version : une seule ligne"));
    }
    let title = texte(objet, "title", TITRE_MAX, "invalid_title")?;
    if title.contains('\n') {
        return Err(refus("invalid_title", "titre : une seule ligne"));
    }
    let intro = texte(objet, "intro", INTRO_MAX, "invalid_intro")?;
    let warning = texte(objet, "warning", AVERTISSEMENT_MAX, "invalid_warning")?;
    if warning.contains('\n') {
        return Err(refus("invalid_warning", "avertissement : une seule ligne"));
    }
    let highlights = liste(objet, "highlights")?;
    if highlights.len() > UNE_MAX {
        return Err(refus(
            "invalid_highlights",
            &format!("{UNE_MAX} éléments à la une au plus"),
        ));
    }
    let listes = [
        liste(objet, LISTES[0])?,
        liste(objet, LISTES[1])?,
        liste(objet, LISTES[2])?,
    ];
    let style = match champ(objet, "style") {
        None | Some(Value::Null) => STYLES[0].to_string(),
        Some(Value::String(s)) if STYLES.contains(&s.as_str()) => s.clone(),
        Some(_) => return Err(refus("invalid_style", "style : standard ou majeure")),
    };
    let big_number = texte(objet, "big_number", CHIFFRE_MAX, "invalid_big_number")?;
    if big_number.contains('\n') {
        return Err(refus(
            "invalid_big_number",
            "grand chiffre : une seule ligne",
        ));
    }
    let illustration = illustration(objet)?;
    let welcome = etapes(objet)?;
    let published = match champ(objet, "published") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err(mauvais()),
    };
    if version.is_empty() && title.is_empty() {
        return Err(refus("empty_entry", "une version ou un titre est requis"));
    }
    if intro.is_empty() && highlights.is_empty() && listes.iter().all(Vec::is_empty) {
        return Err(refus(
            "empty_entry",
            "une introduction ou au moins une ligne est requise",
        ));
    }
    Ok(Note {
        version,
        title,
        intro,
        warning,
        highlights,
        listes,
        style,
        big_number,
        illustration,
        welcome,
        published,
    })
}

fn illustration(objet: &Map<String, Value>) -> Result<String, Response> {
    let s = texte(
        objet,
        "illustration",
        ILLUSTRATION_MAX,
        "invalid_illustration",
    )?;
    let bas = s.to_lowercase();
    if !s.is_empty()
        && (!bas.starts_with("<svg") || bas.contains("<script") || bas.contains("<foreignobject"))
    {
        return Err(refus(
            "invalid_illustration",
            "illustration : un SVG, sans script ni foreignObject",
        ));
    }
    Ok(s)
}

fn etapes(objet: &Map<String, Value>) -> Result<Vec<(String, String)>, Response> {
    let brut = match champ(objet, "welcome") {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(a)) => a,
        Some(_) => return Err(mauvais()),
    };
    let mut l = Vec::new();
    for v in brut {
        let Value::Object(o) = v else {
            return Err(mauvais());
        };
        let titre = texte(o, "title", ETAPE_TITRE_MAX, "invalid_welcome")?;
        let corps = texte(o, "text", ETAPE_TEXTE_MAX, "invalid_welcome")?;
        if titre.contains('\n') {
            return Err(refus(
                "invalid_welcome",
                "étape : titre sur une seule ligne",
            ));
        }
        if !titre.is_empty() || !corps.is_empty() {
            l.push((titre, corps));
        }
    }
    if l.len() > ETAPES_MAX {
        return Err(refus(
            "invalid_welcome",
            &format!("{ETAPES_MAX} étapes de bienvenue au plus"),
        ));
    }
    Ok(l)
}

fn etapes_json(n: &Note) -> Value {
    n.welcome
        .iter()
        .map(|(t, x)| json!({ "title": t, "text": x }))
        .collect()
}

fn colonnes() -> String {
    format!(
        "id::text, version, title, intro, new, improvements, fixes, {}, {}, warning, highlights, style, big_number, illustration, welcome",
        horodatage("published_at"),
        horodatage("updated_at")
    )
}

fn ligne(r: &PgRow) -> Result<Value, sqlx::Error> {
    let publiee: Option<String> = r.try_get(7)?;
    Ok(json!({
        "id": r.try_get::<String, _>(0)?,
        "version": r.try_get::<String, _>(1)?,
        "title": r.try_get::<String, _>(2)?,
        "intro": r.try_get::<String, _>(3)?,
        "new": r.try_get::<Vec<String>, _>(4)?,
        "improvements": r.try_get::<Vec<String>, _>(5)?,
        "fixes": r.try_get::<Vec<String>, _>(6)?,
        "published_at": publiee.as_deref().map(rfc3339),
        "updated_at": rfc3339(&r.try_get::<String, _>(8)?),
        "warning": r.try_get::<String, _>(9)?,
        "highlights": r.try_get::<Vec<String>, _>(10)?,
        "style": r.try_get::<String, _>(11)?,
        "big_number": r.try_get::<String, _>(12)?,
        "illustration": r.try_get::<String, _>(13)?,
        "welcome": r.try_get::<Value, _>(14)?,
    }))
}

fn lignes(l: &[PgRow]) -> Result<Vec<Value>, Response> {
    l.iter().map(ligne).collect::<Result<_, _>>().map_err(bd)
}

fn libelle(n: &Note) -> String {
    match (n.version.is_empty(), n.title.is_empty()) {
        (false, false) => format!("{} · {}", n.version, n.title),
        (false, true) => n.version.clone(),
        _ => n.title.clone(),
    }
}

fn annoncer(state: &AppState, entree: &Value) {
    let mut ids: Vec<String> = state
        .hub()
        .clients()
        .into_iter()
        .map(|c| c.user_id)
        .collect();
    ids.sort();
    ids.dedup();
    state.hub().publish(&ids, EVENEMENT, entree);
}

async fn publiees(State(state): State<AppState>, ActiveUser(u): ActiveUser) -> Reponse {
    let pool = pool(&state)?;
    let l = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {} FROM changelog_entries WHERE published_at IS NOT NULL
         ORDER BY published_at DESC, created_at DESC LIMIT {PUBLIEES_MAX}",
        colonnes()
    )))
    .fetch_all(pool)
    .await
    .map_err(bd)?;
    let (vu, non_lues): (Option<String>, i64) = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {}, (SELECT count(*) FROM changelog_entries c
            WHERE c.published_at > coalesce(u.changelog_seen_at, u.created_at))
         FROM users u WHERE u.id = $1::uuid",
        horodatage("u.changelog_seen_at")
    )))
    .bind(&u.id)
    .fetch_one(pool)
    .await
    .map_err(bd)?;
    Ok(write_json(
        StatusCode::OK,
        &json!({ "entries": lignes(&l)?, "unread": non_lues, "seen_at": vu.as_deref().map(rfc3339) }),
    ))
}

async fn vues(State(state): State<AppState>, ActiveUser(u): ActiveUser) -> Reponse {
    let pool = pool(&state)?;
    sqlx::query("UPDATE users SET changelog_seen_at = now() WHERE id = $1::uuid")
        .bind(&u.id)
        .execute(pool)
        .await
        .map_err(bd)?;
    Ok(sans_contenu())
}

async fn toutes(State(state): State<AppState>, _: Admin) -> Reponse {
    let pool = pool(&state)?;
    let l = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {} FROM changelog_entries
         ORDER BY coalesce(published_at, updated_at) DESC, created_at DESC",
        colonnes()
    )))
    .fetch_all(pool)
    .await
    .map_err(bd)?;
    Ok(write_json(StatusCode::OK, &Value::Array(lignes(&l)?)))
}

async fn lire(pool: &PgPool, id: &str) -> Result<Value, Response> {
    let r = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {} FROM changelog_entries WHERE id = $1::uuid",
        colonnes()
    )))
    .bind(id)
    .fetch_optional(pool)
    .await
    .map_err(bd)?
    .ok_or_else(|| non_trouve("introuvable"))?;
    ligne(&r).map_err(bd)
}

async fn creer(State(state): State<AppState>, Admin(idn): Admin, corps: Body) -> Reponse {
    let pool = pool(&state)?;
    let n = lire_note(&decode(corps).await?)?;
    let [nouveau, amelioration, correctif] = &n.listes;
    let id: String = sqlx::query_scalar(
        "INSERT INTO changelog_entries (version, title, intro, new, improvements, fixes, published_at, warning, highlights, style, big_number, illustration, welcome)
         VALUES ($1, $2, $3, $4, $5, $6, CASE WHEN $7 THEN now() END, $8, $9, $10, $11, $12, $13) RETURNING id::text",
    )
    .bind(&n.version)
    .bind(&n.title)
    .bind(&n.intro)
    .bind(nouveau)
    .bind(amelioration)
    .bind(correctif)
    .bind(n.published)
    .bind(&n.warning)
    .bind(&n.highlights)
    .bind(&n.style)
    .bind(&n.big_number)
    .bind(&n.illustration)
    .bind(etapes_json(&n))
    .fetch_one(pool)
    .await
    .map_err(bd)?;
    let action = if n.published {
        "note de version publiée"
    } else {
        "note de version créée"
    };
    journaliser(pool, &idn.sub, action, &libelle(&n)).await;
    let entree = lire(pool, &id).await?;
    if n.published {
        annoncer(&state, &entree);
    }
    Ok(write_json(StatusCode::CREATED, &entree))
}

async fn modifier(
    State(state): State<AppState>,
    Admin(idn): Admin,
    Path(id): Path<String>,
    corps: Body,
) -> Reponse {
    if !uuid_valide(&id) {
        return Err(non_trouve("introuvable"));
    }
    let pool = pool(&state)?;
    let n = lire_note(&decode(corps).await?)?;
    let [nouveau, amelioration, correctif] = &n.listes;
    let avant: Option<bool> = sqlx::query_scalar(
        "SELECT published_at IS NOT NULL FROM changelog_entries WHERE id = $1::uuid FOR UPDATE",
    )
    .bind(&id)
    .fetch_optional(pool)
    .await
    .map_err(bd)?;
    let Some(deja_publiee) = avant else {
        return Err(non_trouve("introuvable"));
    };
    sqlx::query(
        "UPDATE changelog_entries SET version = $2, title = $3, intro = $4, new = $5, improvements = $6, fixes = $7,
            published_at = CASE WHEN $8 THEN coalesce(published_at, now()) END, updated_at = now(),
            warning = $9, highlights = $10, style = $11, big_number = $12, illustration = $13, welcome = $14
         WHERE id = $1::uuid",
    )
    .bind(&id)
    .bind(&n.version)
    .bind(&n.title)
    .bind(&n.intro)
    .bind(nouveau)
    .bind(amelioration)
    .bind(correctif)
    .bind(n.published)
    .bind(&n.warning)
    .bind(&n.highlights)
    .bind(&n.style)
    .bind(&n.big_number)
    .bind(&n.illustration)
    .bind(etapes_json(&n))
    .execute(pool)
    .await
    .map_err(bd)?;
    let action = match (deja_publiee, n.published) {
        (false, true) => "note de version publiée",
        (true, false) => "note de version dépubliée",
        _ => "note de version modifiée",
    };
    journaliser(pool, &idn.sub, action, &libelle(&n)).await;
    let entree = lire(pool, &id).await?;
    if n.published {
        annoncer(&state, &entree);
    }
    Ok(write_json(StatusCode::OK, &entree))
}

async fn supprimer(
    State(state): State<AppState>,
    Admin(idn): Admin,
    Path(id): Path<String>,
) -> Reponse {
    if !uuid_valide(&id) {
        return Err(non_trouve("introuvable"));
    }
    let pool = pool(&state)?;
    let (version, title): (String, String) = sqlx::query_as(
        "DELETE FROM changelog_entries WHERE id = $1::uuid RETURNING version, title",
    )
    .bind(&id)
    .fetch_optional(pool)
    .await
    .map_err(bd)?
    .ok_or_else(|| non_trouve("introuvable"))?;
    let cible = [version, title]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    journaliser(pool, &idn.sub, "note de version supprimée", &cible).await;
    Ok(sans_contenu())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        identity::Cred,
        servers::tests::{Env, appel, env_avec, membre},
        testutil::Requete,
    };

    fn droits(r: &Requete) -> (u16, Vec<u8>) {
        crate::testutil::reponse_droits(r, |sub, p| {
            !crate::testutil::est_admin(p) || sub == "sub-root"
        })
    }

    async fn env() -> Option<(Env, String)> {
        let e = env_avec(droits).await?;
        membre(&e, "root").await;
        let alice = membre(&e, "alice").await;
        Some((e, alice))
    }

    fn objet(v: Value) -> Map<String, Value> {
        match v {
            Value::Object(m) => m,
            _ => unreachable!(),
        }
    }

    async fn code(v: Value) -> String {
        let rep = lire_note(&objet(v)).unwrap_err();
        assert_eq!(rep.status(), StatusCode::BAD_REQUEST);
        let octets = axum::body::to_bytes(rep.into_body(), 1 << 16)
            .await
            .unwrap();
        serde_json::from_slice::<Value>(&octets).unwrap()["error"]
            .as_str()
            .unwrap()
            .to_string()
    }

    #[test]
    fn note_lue_et_nettoyee() {
        let n = lire_note(&objet(json!({
            "version": " 1.2.0 ",
            "title": "",
            "warning": " Attention ",
            "highlights": [" Titre : texte "],
            "new": ["  Un  ", "", "Deux"],
            "fixes": ["Trois"],
            "published": true
        })))
        .unwrap();
        assert_eq!(
            n,
            Note {
                version: "1.2.0".into(),
                title: String::new(),
                intro: String::new(),
                warning: "Attention".into(),
                highlights: vec!["Titre : texte".into()],
                listes: [
                    vec!["Un".into(), "Deux".into()],
                    vec![],
                    vec!["Trois".into()]
                ],
                style: "standard".into(),
                big_number: String::new(),
                illustration: String::new(),
                welcome: vec![],
                published: true,
            }
        );
        assert_eq!(libelle(&n), "1.2.0");
    }

    #[tokio::test]
    async fn note_refusee() {
        for (corps, attendu) in [
            (json!({ "new": ["Un"] }), "empty_entry"),
            (json!({ "version": "1.0.0" }), "empty_entry"),
            (
                json!({ "version": "1".repeat(33), "new": ["Un"] }),
                "invalid_version",
            ),
            (json!({ "title": "a\nb", "new": ["Un"] }), "invalid_title"),
            (json!({ "title": "T", "new": ["a\nb"] }), "invalid_items"),
            (
                json!({ "title": "T", "fixes": vec!["x"; 31] }),
                "invalid_items",
            ),
            (json!({ "title": "T", "new": "Un" }), "bad_request"),
            (
                json!({ "title": "T", "highlights": ["a", "b", "c", "d"] }),
                "invalid_highlights",
            ),
            (
                json!({ "title": "T", "intro": "x", "warning": "a\nb" }),
                "invalid_warning",
            ),
            (
                json!({ "title": "T", "intro": "x", "published": "oui" }),
                "bad_request",
            ),
            (
                json!({ "title": "T", "intro": "x", "style": "geante" }),
                "invalid_style",
            ),
            (
                json!({ "title": "T", "intro": "x", "illustration": "<svg><script>x</script></svg>" }),
                "invalid_illustration",
            ),
            (
                json!({ "title": "T", "intro": "x", "illustration": "<img src=x>" }),
                "invalid_illustration",
            ),
            (
                json!({ "title": "T", "intro": "x", "welcome": vec![json!({ "title": "a" }); 5] }),
                "invalid_welcome",
            ),
            (
                json!({ "title": "T", "intro": "x", "welcome": ["a"] }),
                "bad_request",
            ),
        ] {
            assert_eq!(code(corps.clone()).await, attendu, "{corps}");
        }
    }

    fn ecouter(e: &Env, id: &str) -> tokio::sync::mpsc::Receiver<String> {
        e.state
            .hub()
            .register(
                id,
                Cred {
                    value: "x".into(),
                    cookie: false,
                },
            )
            .1
    }

    #[tokio::test]
    async fn droits_des_routes() {
        let Some((e, _)) = env().await else { return };
        let id = "00000000-0000-0000-0000-0000000000aa";
        for (m, c) in [
            ("GET", "/admin/changelog".to_string()),
            ("POST", "/admin/changelog".to_string()),
            ("PUT", format!("/admin/changelog/{id}")),
            ("DELETE", format!("/admin/changelog/{id}")),
        ] {
            let (s, v) = appel(&e, "alice", m, &c, Some("{}")).await;
            assert_eq!(
                (s, &v["error"]),
                (StatusCode::FORBIDDEN, &json!("forbidden")),
                "{m} {c}"
            );
            let (s, _) = appel(&e, "root", m, &c, Some("{}")).await;
            assert!(
                s != StatusCode::FORBIDDEN && s != StatusCode::UNAUTHORIZED,
                "{m} {c}"
            );
        }
        let (s, _) = appel(&e, "alice", "GET", "/changelog", None).await;
        assert_eq!(s, StatusCode::OK);
        let (s, _) = appel(&e, "alice", "POST", "/changelog/seen", None).await;
        assert_eq!(s, StatusCode::NO_CONTENT);
    }

    #[tokio::test]
    async fn brouillon_publication_et_lecture() {
        let Some((e, alice)) = env().await else {
            return;
        };
        let (_, v) = appel(&e, "alice", "GET", "/changelog", None).await;
        let deja = v["entries"].as_array().unwrap().len();
        assert_eq!(
            v["unread"], 0,
            "aucune note antérieure au compte n'est non lue"
        );

        let (s, brouillon) = appel(
            &e,
            "root",
            "POST",
            "/admin/changelog",
            Some(r#"{"version":"9.0.0","title":"Grande mise à jour","new":["Un"],"improvements":["Deux"]}"#),
        )
        .await;
        assert_eq!(s, StatusCode::CREATED);
        assert_eq!(brouillon["published_at"], Value::Null);
        let (_, v) = appel(&e, "alice", "GET", "/changelog", None).await;
        assert_eq!(
            (v["entries"].as_array().unwrap().len(), &v["unread"]),
            (deja, &json!(0))
        );
        let (_, l) = appel(&e, "root", "GET", "/admin/changelog", None).await;
        assert_eq!(l[0]["id"], brouillon["id"]);

        let mut rx = ecouter(&e, &alice);
        let chemin = format!("/admin/changelog/{}", brouillon["id"].as_str().unwrap());
        let (s, publiee) = appel(
            &e,
            "root",
            "PUT",
            &chemin,
            Some(r#"{"version":"9.0.0","title":"Grande mise à jour","warning":"Prudence","highlights":["Titre : texte"],"new":["Un"],"fixes":["Trois"],"style":"majeure","big_number":"9.0","illustration":"<svg viewBox=\"0 0 1 1\"></svg>","welcome":[{"title":"Bienvenue","text":"Texte"},{"title":"","text":""}],"published":true}"#),
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        assert!(publiee["published_at"].is_string());
        assert_eq!(publiee["fixes"], json!(["Trois"]));
        assert_eq!(
            (&publiee["warning"], &publiee["highlights"]),
            (&json!("Prudence"), &json!(["Titre : texte"]))
        );
        assert_eq!(
            (
                &publiee["style"],
                &publiee["big_number"],
                &publiee["welcome"]
            ),
            (
                &json!("majeure"),
                &json!("9.0"),
                &json!([{ "title": "Bienvenue", "text": "Texte" }])
            )
        );
        assert_eq!(publiee["illustration"], r#"<svg viewBox="0 0 1 1"></svg>"#);
        let recu: Value = serde_json::from_str(&rx.try_recv().unwrap()).unwrap();
        assert_eq!(
            (&recu["type"], &recu["data"]["id"]),
            (&json!(EVENEMENT), &brouillon["id"])
        );

        let (_, v) = appel(&e, "alice", "GET", "/changelog", None).await;
        assert_eq!(v["entries"][0]["title"], "Grande mise à jour");
        assert_eq!(v["unread"], 1);
        appel(&e, "alice", "POST", "/changelog/seen", None).await;
        let (_, v) = appel(&e, "alice", "GET", "/changelog", None).await;
        assert_eq!(v["unread"], 0);
        assert!(v["seen_at"].is_string());

        let (_, encore) = appel(
            &e,
            "root",
            "PUT",
            &chemin,
            Some(r#"{"version":"9.0.0","title":"Corrigée","new":["Un"],"published":true}"#),
        )
        .await;
        assert_eq!(
            encore["published_at"], publiee["published_at"],
            "date de publication gardée"
        );

        let (_, retiree) = appel(
            &e,
            "root",
            "PUT",
            &chemin,
            Some(r#"{"version":"9.0.0","new":["Un"],"published":false}"#),
        )
        .await;
        assert_eq!(retiree["published_at"], Value::Null);
        let (s, _) = appel(&e, "root", "DELETE", &chemin, None).await;
        assert_eq!(s, StatusCode::NO_CONTENT);
        let (s, _) = appel(&e, "root", "DELETE", &chemin, None).await;
        assert_eq!(s, StatusCode::NOT_FOUND);
        let (s, _) = appel(
            &e,
            "root",
            "PUT",
            "/admin/changelog/pas-un-uuid",
            Some(r#"{"title":"T","intro":"x"}"#),
        )
        .await;
        assert_eq!(s, StatusCode::NOT_FOUND);

        let journal: Vec<String> = sqlx::query_scalar("SELECT action FROM admin_log ORDER BY id")
            .fetch_all(e.state.pool().ok().unwrap())
            .await
            .unwrap();
        assert_eq!(
            journal,
            [
                "note de version créée",
                "note de version publiée",
                "note de version modifiée",
                "note de version dépubliée",
                "note de version supprimée"
            ]
        );
    }

    #[tokio::test]
    async fn non_lues_depuis_l_inscription() {
        let Some((e, _)) = env().await else { return };
        let pool = e.state.pool().ok().unwrap();
        sqlx::query(
            "INSERT INTO changelog_entries (title, intro, published_at) VALUES
             ('Avant', 'x', now() - interval '1 day'), ('Après', 'x', now() + interval '1 minute')",
        )
        .execute(pool)
        .await
        .unwrap();
        let (_, v) = appel(&e, "alice", "GET", "/changelog", None).await;
        assert_eq!(v["unread"], 1);
        assert_eq!(v["seen_at"], Value::Null);
        assert_eq!(v["entries"][0]["title"], "Après");
    }
}
