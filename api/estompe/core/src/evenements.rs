use axum::{
    body::Body,
    extract::{Path, State},
    http::StatusCode,
    response::Response,
    routing::{get, put},
};
use serde_json::{Map, Value, json};
use sqlx::{PgPool, Row, postgres::PgRow};
use utoipa::openapi::HttpMethod;
use utoipa_axum::router::OpenApiRouter;

use crate::{
    administration::{Admin, journaliser},
    http::{champ, decode, write_err, write_json},
    openapi,
    servers::{bd, horodatage, mauvais, non_trouve, pool, rfc3339, sans_contenu, uuid_valide},
    state::AppState,
};

pub const EVENEMENT: &str = "events.updated";
pub const DECORS: [&str; 4] = ["noel", "valentin", "paques", "halloween"];
const NOM_MAX: usize = 60;
const SURTITRE_MAX: usize = 60;
const MESSAGE_MAX: usize = 160;
const DUREE_MAX: i64 = 92;
const PUBLICS_MAX: i64 = 20;

type Reponse = Result<Response, Response>;

pub fn router() -> OpenApiRouter<AppState> {
    let mut routeur = OpenApiRouter::new()
        .route("/events", get(publics))
        .route("/admin/events", get(tous).post(creer))
        .route("/admin/events/{id}", put(modifier).delete(supprimer));
    for (methode, chemin, tag, resume, reponses) in DOC {
        let mut op = openapi::operation(tag, resume, reponses, chemin);
        if *chemin == "/events" {
            op.security = Some(vec![]);
        }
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
    "bad_request / invalid_decor / invalid_name / invalid_dates / invalid_subtitle / invalid_message",
);

const DOC: &[Doc] = &[
    (
        HttpMethod::Get,
        "/events",
        "compte",
        "Évènements actifs pas encore terminés (décor de l'interface), du plus proche au plus lointain. Sans session : la page de connexion s'en sert",
        &[("200", "ok — {events}")],
    ),
    (
        HttpMethod::Get,
        "/admin/events",
        "administration",
        "Tous les évènements, actifs ou non, du plus récent au plus ancien. Permission `estompe:admin.events`",
        &[("200", "ok"), NON_AUTH, INTERDIT],
    ),
    (
        HttpMethod::Post,
        "/admin/events",
        "administration",
        "Crée un évènement (décor, nom, dates de début et de fin incluses, actif, surtitre et message facultatifs). Journalisé. Permission `estompe:admin.events`",
        &[("201", "ok"), INVALIDE, NON_AUTH, INTERDIT],
    ),
    (
        HttpMethod::Put,
        "/admin/events/{id}",
        "administration",
        "Modifie un évènement. Journalisé. Permission `estompe:admin.events`",
        &[("200", "ok"), INVALIDE, NON_AUTH, INTERDIT, INTROUVABLE],
    ),
    (
        HttpMethod::Delete,
        "/admin/events/{id}",
        "administration",
        "Supprime un évènement. Journalisé. Permission `estompe:admin.events`",
        &[("204", "ok"), NON_AUTH, INTERDIT, INTROUVABLE],
    ),
];

#[derive(Debug, PartialEq)]
struct Evenement {
    decor: String,
    nom: String,
    debut: String,
    fin: String,
    actif: bool,
    surtitre: String,
    message: String,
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
    if s.chars().count() > max || s.chars().any(char::is_control) {
        return Err(refus(
            code,
            &format!("{nom} : une ligne de {max} caractères au plus"),
        ));
    }
    Ok(s)
}

fn jour(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let nombre = |r: std::ops::Range<usize>| -> Option<i64> {
        let t = &s[r];
        t.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| t.parse().ok())?
    };
    let (a, m, j) = (nombre(0..4)?, nombre(5..7)?, nombre(8..10)?);
    let bissextile = (a % 4 == 0 && a % 100 != 0) || a % 400 == 0;
    let jours = [
        31,
        if bissextile { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if !(2000..=2100).contains(&a) || !(1..=12).contains(&m) || j < 1 || j > jours[m as usize - 1] {
        return None;
    }
    let (a2, m2) = if m <= 2 { (a - 1, m + 9) } else { (a, m - 3) };
    Some(365 * a2 + a2 / 4 - a2 / 100 + a2 / 400 + (153 * m2 + 2) / 5 + j)
}

fn lire_evenement(objet: &Map<String, Value>) -> Result<Evenement, Response> {
    let decor = match champ(objet, "decor") {
        Some(Value::String(s)) if DECORS.contains(&s.as_str()) => s.clone(),
        _ => {
            return Err(refus(
                "invalid_decor",
                &format!("décor attendu parmi : {}", DECORS.join(", ")),
            ));
        }
    };
    let nom = texte(objet, "name", NOM_MAX, "invalid_name")?;
    if nom.is_empty() {
        return Err(refus("invalid_name", "nom requis"));
    }
    let date = |cle: &str| match champ(objet, cle) {
        Some(Value::String(s)) => jour(s).map(|n| (s.clone(), n)),
        _ => None,
    };
    let (Some((debut, d)), Some((fin, f))) = (date("starts_on"), date("ends_on")) else {
        return Err(refus(
            "invalid_dates",
            "dates de début et de fin attendues au format AAAA-MM-JJ",
        ));
    };
    if f < d || f - d >= DUREE_MAX {
        return Err(refus(
            "invalid_dates",
            &format!("la fin suit le début, {DUREE_MAX} jours au plus"),
        ));
    }
    let actif = match champ(objet, "active") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err(mauvais()),
    };
    Ok(Evenement {
        decor,
        nom,
        debut,
        fin,
        actif,
        surtitre: texte(objet, "subtitle", SURTITRE_MAX, "invalid_subtitle")?,
        message: texte(objet, "message", MESSAGE_MAX, "invalid_message")?,
    })
}

fn colonnes() -> String {
    format!(
        "id::text, decor, nom, debut::text, fin::text, actif, surtitre, message, {}",
        horodatage("updated_at")
    )
}

fn ligne(r: &PgRow) -> Result<Value, sqlx::Error> {
    Ok(json!({
        "id": r.try_get::<String, _>(0)?,
        "decor": r.try_get::<String, _>(1)?,
        "name": r.try_get::<String, _>(2)?,
        "starts_on": r.try_get::<String, _>(3)?,
        "ends_on": r.try_get::<String, _>(4)?,
        "active": r.try_get::<bool, _>(5)?,
        "subtitle": r.try_get::<String, _>(6)?,
        "message": r.try_get::<String, _>(7)?,
        "updated_at": rfc3339(&r.try_get::<String, _>(8)?),
    }))
}

fn lignes(l: &[PgRow]) -> Result<Vec<Value>, Response> {
    l.iter().map(ligne).collect::<Result<_, _>>().map_err(bd)
}

async fn liste_publique(pool: &PgPool) -> Result<Vec<Value>, Response> {
    let l = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {} FROM evenements WHERE actif AND fin >= current_date - 1
         ORDER BY debut, created_at LIMIT {PUBLICS_MAX}",
        colonnes()
    )))
    .fetch_all(pool)
    .await
    .map_err(bd)?;
    let mut v = lignes(&l)?;
    for e in &mut v {
        if let Some(o) = e.as_object_mut() {
            o.remove("active");
            o.remove("updated_at");
        }
    }
    Ok(v)
}

async fn annoncer(state: &AppState) {
    let mut ids: Vec<String> = state
        .hub()
        .clients()
        .into_iter()
        .map(|c| c.user_id)
        .collect();
    if ids.is_empty() {
        return;
    }
    ids.sort();
    ids.dedup();
    let Ok(pool) = pool(state) else { return };
    if let Ok(l) = liste_publique(pool).await {
        state.publier(&ids, EVENEMENT, &json!({ "events": l }));
    }
}

async fn publics(State(state): State<AppState>) -> Reponse {
    let pool = pool(&state)?;
    Ok(write_json(
        StatusCode::OK,
        &json!({ "events": liste_publique(pool).await? }),
    ))
}

async fn tous(State(state): State<AppState>, _: Admin) -> Reponse {
    let pool = pool(&state)?;
    let l = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {} FROM evenements ORDER BY debut DESC, created_at DESC",
        colonnes()
    )))
    .fetch_all(pool)
    .await
    .map_err(bd)?;
    Ok(write_json(StatusCode::OK, &Value::Array(lignes(&l)?)))
}

async fn lire(pool: &PgPool, id: &str) -> Result<Value, Response> {
    let r = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {} FROM evenements WHERE id = $1::uuid",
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
    let e = lire_evenement(&decode(corps).await?)?;
    let id: String = sqlx::query_scalar(
        "INSERT INTO evenements (decor, nom, debut, fin, actif, surtitre, message)
         VALUES ($1, $2, $3::date, $4::date, $5, $6, $7) RETURNING id::text",
    )
    .bind(&e.decor)
    .bind(&e.nom)
    .bind(&e.debut)
    .bind(&e.fin)
    .bind(e.actif)
    .bind(&e.surtitre)
    .bind(&e.message)
    .fetch_one(pool)
    .await
    .map_err(bd)?;
    journaliser(pool, &idn.sub, "évènement créé", &e.nom).await;
    let v = lire(pool, &id).await?;
    if e.actif {
        annoncer(&state).await;
    }
    Ok(write_json(StatusCode::CREATED, &v))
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
    let e = lire_evenement(&decode(corps).await?)?;
    let avant: Option<bool> = sqlx::query_scalar(
        "UPDATE evenements n SET decor = $2, nom = $3, debut = $4::date, fin = $5::date, actif = $6,
            surtitre = $7, message = $8, updated_at = now()
         FROM evenements a WHERE n.id = $1::uuid AND a.id = n.id RETURNING a.actif",
    )
    .bind(&id)
    .bind(&e.decor)
    .bind(&e.nom)
    .bind(&e.debut)
    .bind(&e.fin)
    .bind(e.actif)
    .bind(&e.surtitre)
    .bind(&e.message)
    .fetch_optional(pool)
    .await
    .map_err(bd)?;
    let Some(etait_actif) = avant else {
        return Err(non_trouve("introuvable"));
    };
    let action = match (etait_actif, e.actif) {
        (false, true) => "évènement activé",
        (true, false) => "évènement désactivé",
        _ => "évènement modifié",
    };
    journaliser(pool, &idn.sub, action, &e.nom).await;
    let v = lire(pool, &id).await?;
    if etait_actif || e.actif {
        annoncer(&state).await;
    }
    Ok(write_json(StatusCode::OK, &v))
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
    let (nom, actif): (String, bool) =
        sqlx::query_as("DELETE FROM evenements WHERE id = $1::uuid RETURNING nom, actif")
            .bind(&id)
            .fetch_optional(pool)
            .await
            .map_err(bd)?
            .ok_or_else(|| non_trouve("introuvable"))?;
    journaliser(pool, &idn.sub, "évènement supprimé", &nom).await;
    if actif {
        annoncer(&state).await;
    }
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
    use axum::http::Request;
    use tower::ServiceExt;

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
        let rep = lire_evenement(&objet(v)).unwrap_err();
        assert_eq!(rep.status(), StatusCode::BAD_REQUEST);
        let octets = axum::body::to_bytes(rep.into_body(), 1 << 16)
            .await
            .unwrap();
        serde_json::from_slice::<Value>(&octets).unwrap()["error"]
            .as_str()
            .unwrap()
            .to_string()
    }

    async fn anonyme(e: &Env, chemin: &str) -> (StatusCode, Value) {
        let r = Request::builder().uri(chemin).body(Body::empty()).unwrap();
        let rep = e.app.clone().oneshot(r).await.unwrap();
        let statut = rep.status();
        let octets = axum::body::to_bytes(rep.into_body(), 1 << 20)
            .await
            .unwrap();
        (statut, serde_json::from_slice(&octets).unwrap())
    }

    #[test]
    fn dates_lues() {
        assert_eq!(
            jour("2026-12-25").unwrap() - jour("2026-12-01").unwrap(),
            24
        );
        assert_eq!(
            jour("2027-01-06").unwrap() - jour("2026-12-01").unwrap(),
            36
        );
        assert_eq!(jour("2028-03-01").unwrap() - jour("2028-02-28").unwrap(), 2);
        for faux in [
            "2026-02-29",
            "2026-13-01",
            "2026-12-32",
            "26-12-01",
            "2026/12/01",
            "2026-1a-01",
            "+026-12-01",
        ] {
            assert_eq!(jour(faux), None, "{faux}");
        }
    }

    #[test]
    fn evenement_lu_et_nettoye() {
        let e = lire_evenement(&objet(json!({
            "decor": "noel",
            "name": " Noël ",
            "starts_on": "2026-12-01",
            "ends_on": "2027-01-06",
            "active": true,
            "subtitle": " Bonnes fêtes ",
        })))
        .unwrap();
        for decor in DECORS {
            let o = objet(
                json!({ "decor": decor, "name": "Fête", "starts_on": "2026-12-01", "ends_on": "2026-12-02" }),
            );
            assert_eq!(lire_evenement(&o).unwrap().decor, decor);
        }
        assert_eq!(
            e,
            Evenement {
                decor: "noel".into(),
                nom: "Noël".into(),
                debut: "2026-12-01".into(),
                fin: "2027-01-06".into(),
                actif: true,
                surtitre: "Bonnes fêtes".into(),
                message: String::new(),
            }
        );
    }

    #[tokio::test]
    async fn evenement_refuse() {
        let base = || {
            objet(
                json!({ "decor": "noel", "name": "Noël", "starts_on": "2026-12-01", "ends_on": "2026-12-31" }),
            )
        };
        let avec = |cle: &str, v: Value| {
            let mut o = base();
            o.insert(cle.into(), v);
            Value::Object(o)
        };
        for (corps, attendu) in [
            (avec("decor", json!("carnaval")), "invalid_decor"),
            (avec("decor", Value::Null), "invalid_decor"),
            (avec("name", json!("  ")), "invalid_name"),
            (avec("name", json!("x".repeat(61))), "invalid_name"),
            (avec("ends_on", json!("2026-11-30")), "invalid_dates"),
            (avec("ends_on", json!("2027-03-03")), "invalid_dates"),
            (avec("starts_on", json!("2026-12-1")), "invalid_dates"),
            (avec("subtitle", json!("a\nb")), "invalid_subtitle"),
            (avec("message", json!("x".repeat(161))), "invalid_message"),
            (avec("active", json!("oui")), "bad_request"),
        ] {
            assert_eq!(code(corps.clone()).await, attendu, "{corps}");
        }
    }

    #[tokio::test]
    async fn droits_des_routes() {
        let Some((e, _)) = env().await else { return };
        let id = "00000000-0000-0000-0000-0000000000aa";
        for (m, c) in [
            ("GET", "/admin/events".to_string()),
            ("POST", "/admin/events".to_string()),
            ("PUT", format!("/admin/events/{id}")),
            ("DELETE", format!("/admin/events/{id}")),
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
        let (s, v) = anonyme(&e, "/events").await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(v["events"], json!([]), "Noël livré désactivé");
    }

    #[tokio::test]
    async fn activation_lecture_publique_et_annonce() {
        let Some((e, alice)) = env().await else {
            return;
        };
        let (_, l) = appel(&e, "root", "GET", "/admin/events", None).await;
        assert_eq!(l.as_array().unwrap().len(), 1);
        assert_eq!(
            (&l[0]["decor"], &l[0]["active"]),
            (&json!("noel"), &json!(false))
        );

        let mut rx = e
            .state
            .hub()
            .register(
                &alice,
                Cred {
                    value: "x".into(),
                    cookie: false,
                },
            )
            .1;
        let pool = e.state.pool().ok().unwrap();
        let (debut, fin): (String, String) =
            sqlx::query_as("SELECT (current_date - 3)::text, (current_date + 10)::text")
                .fetch_one(pool)
                .await
                .unwrap();
        let corps = json!({ "decor": "noel", "name": "Noël", "starts_on": debut, "ends_on": fin, "active": true, "message": "Joyeuses fêtes" }).to_string();
        let (s, cree) = appel(&e, "root", "POST", "/admin/events", Some(&corps)).await;
        assert_eq!(s, StatusCode::CREATED);
        assert_eq!(cree["starts_on"], json!(debut));
        let recu: Value = serde_json::from_str(&rx.try_recv().unwrap()).unwrap();
        assert_eq!(
            (&recu["type"], &recu["data"]["events"][0]["id"]),
            (&json!(EVENEMENT), &cree["id"])
        );

        let (_, v) = anonyme(&e, "/events").await;
        assert_eq!(v["events"].as_array().unwrap().len(), 1);
        assert_eq!(v["events"][0]["message"], "Joyeuses fêtes");
        assert_eq!(v["events"][0].get("active"), None);

        let chemin = format!("/admin/events/{}", cree["id"].as_str().unwrap());
        let eteint = json!({ "decor": "noel", "name": "Noël", "starts_on": debut, "ends_on": fin, "active": false }).to_string();
        let (s, modifie) = appel(&e, "root", "PUT", &chemin, Some(&eteint)).await;
        assert_eq!((s, &modifie["active"]), (StatusCode::OK, &json!(false)));
        let recu: Value = serde_json::from_str(&rx.try_recv().unwrap()).unwrap();
        assert_eq!(recu["data"]["events"], json!([]));
        let (_, v) = anonyme(&e, "/events").await;
        assert_eq!(v["events"], json!([]));

        let (s, _) = appel(&e, "root", "DELETE", &chemin, None).await;
        assert_eq!(s, StatusCode::NO_CONTENT);
        assert!(
            rx.try_recv().is_err(),
            "un évènement inactif supprimé ne change aucun décor"
        );
        let (s, _) = appel(&e, "root", "DELETE", &chemin, None).await;
        assert_eq!(s, StatusCode::NOT_FOUND);
        let (s, _) = appel(
            &e,
            "root",
            "PUT",
            "/admin/events/pas-un-uuid",
            Some(&eteint),
        )
        .await;
        assert_eq!(s, StatusCode::NOT_FOUND);

        let journal: Vec<String> = sqlx::query_scalar("SELECT action FROM admin_log ORDER BY id")
            .fetch_all(pool)
            .await
            .unwrap();
        assert_eq!(
            journal,
            [
                "évènement créé",
                "évènement désactivé",
                "évènement supprimé"
            ]
        );
    }

    #[tokio::test]
    async fn evenement_termine_masque() {
        let Some((e, _)) = env().await else { return };
        let pool = e.state.pool().ok().unwrap();
        sqlx::query(
            "INSERT INTO evenements (decor, nom, debut, fin, actif) VALUES
                ('noel', 'Passé', current_date - 20, current_date - 2, true),
                ('noel', 'Hier', current_date - 20, current_date - 1, true),
                ('noel', 'Futur', current_date + 30, current_date + 40, true)",
        )
        .execute(pool)
        .await
        .unwrap();
        let (_, v) = anonyme(&e, "/events").await;
        let noms: Vec<&str> = v["events"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["name"].as_str().unwrap())
            .collect();
        assert_eq!(noms, ["Hier", "Futur"]);
    }
}
