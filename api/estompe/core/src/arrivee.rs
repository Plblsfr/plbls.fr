use std::{collections::HashMap, time::Duration};

use axum::{
    body::Body,
    extract::{Path, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::Response,
    routing::{delete, get, post},
};
use reqwest::Method;
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use utoipa::openapi::HttpMethod;
use utoipa_axum::router::OpenApiRouter;

use crate::{
    administration::{ecrire_bot, journaliser},
    api::Auth,
    catalogue,
    http::{champ_texte, decode, write_err, write_json},
    openapi,
    permission::Indisponible,
    relais_aegis::{AdminAcces, indisponible},
    servers::{bd, horodatage, non_trouve, pool, rfc3339, sans_contenu, uuid_valide},
    state::AppState,
    users,
};

const FENETRE: Duration = Duration::from_secs(60);
const LECTURES_PAR_ADRESSE: usize = 60;
const LECTURES_EN_TOUT: usize = 600;
const DEMANDES: usize = 10;

const SERVICES: [(&str, &str, &str); 7] = [
    ("estompe", "Plbls", catalogue::ACCES),
    ("films", "Entracte", "entracte:access"),
    ("stats", "Stats", "sablier:access"),
    ("tirelire", "Tirelire", "tirelire:access"),
    ("griffon", "Griffon", "griffon:access"),
    ("pellicule", "Pellicule", "pellicule:access"),
    ("voyages", "Voyages", "escale:access"),
];

const VIVANT: &str = "i.revoked_at IS NULL AND (i.expires_at IS NULL OR i.expires_at > now())
    AND (i.max_uses IS NULL OR i.uses < i.max_uses OR EXISTS (SELECT 1 FROM invite_access a WHERE a.code = i.code AND a.sub = $2))";

type Doc = (
    HttpMethod,
    &'static str,
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

const DOC: &[Doc] = &[
    (
        HttpMethod::Get,
        "/server-invites/{code}",
        "serveurs",
        "Lire un lien d'invitation, sans compte : nom, version de l'image (0 : aucune), nombre de membres du serveur et pseudo de la personne qui invite. \
         À qui est connecté, ajoute `server_id` s'il est déjà membre et `opens_access` si le lien peut aussi lui ouvrir Plbls",
        LECTURE,
    ),
    (
        HttpMethod::Get,
        "/server-invites/{code}/icon",
        "serveurs",
        "Image du serveur d'un lien d'invitation en cours, sans compte",
        LECTURE,
    ),
    (
        HttpMethod::Post,
        "/server-invites/{code}/access",
        "compte",
        "Entrer dans Plbls par le lien d'un administrateur, avant d'avoir choisi son pseudo. Donne au plus les rôles « Messagerie » et « Membre complet », \
         si l'auteur du lien administre encore les accès ; compte pour une utilisation du lien",
        &[
            ("200", "Accès donné, ou déjà là"),
            ("401", "Non authentifié"),
            (
                "403",
                "`access_required` : ce lien ne donne pas l'accès, il faut le demander",
            ),
            (
                "404",
                "`invalid_code` : lien retiré, expiré, épuisé ou inconnu",
            ),
            ("429", "`rate_limited` : 10 / min"),
            ("503", "`permission_unavailable`"),
        ],
    ),
    (
        HttpMethod::Post,
        "/me/access-requests",
        "compte",
        "Demander l'accès (`service` : `estompe`, `films`, `stats`, `tirelire`, `griffon`, `pellicule` ou `voyages`). \
         Une demande par service ; les administrateurs reçoivent un message privé",
        &[
            ("200", "`state` : `pending`, `refused` ou `granted`"),
            ("400", "Service inconnu"),
            ("401", "Non authentifié"),
            ("403", "`suspended`"),
            ("429", "`rate_limited` : 10 / min"),
            ("503", "`permission_unavailable`"),
        ],
    ),
    (
        HttpMethod::Get,
        "/admin/acces/requests",
        "administration",
        "Demandes d'accès sans réponse, les plus anciennes d'abord",
        &[
            ("200", "ok"),
            ("401", "Non authentifié"),
            ("403", "Réservé aux administrateurs des accès"),
            ("503", "`permission_unavailable`"),
        ],
    ),
    (
        HttpMethod::Delete,
        "/admin/acces/requests/{id}",
        "administration",
        "Refuser une demande d'accès : la personne le lit sur sa page",
        &[
            ("204", "ok"),
            ("401", "Non authentifié"),
            ("403", "Réservé aux administrateurs des accès"),
            ("404", "Demande introuvable ou déjà traitée"),
        ],
    ),
];

const LECTURE: &[(&str, &str)] = &[
    ("200", "ok"),
    (
        "404",
        "`invalid_code` : lien retiré, expiré, épuisé ou inconnu",
    ),
    (
        "429",
        "`rate_limited` : 60 / min par adresse, 600 / min en tout",
    ),
];

pub fn router() -> OpenApiRouter<AppState> {
    let mut routeur = OpenApiRouter::new()
        .route("/server-invites/{code}", get(lire))
        .route("/server-invites/{code}/icon", get(image))
        .route("/server-invites/{code}/access", post(entrer))
        .route("/me/access-requests", post(demander))
        .route("/admin/acces/requests", get(demandes))
        .route("/admin/acces/requests/{id}", delete(refuser));
    for (methode, chemin, tag, resume, reponses) in DOC {
        let mut op = openapi::operation(tag, resume, reponses, chemin);
        if reponses.as_ptr() == LECTURE.as_ptr() {
            op.security = Some(vec![]);
        }
        routeur = openapi::documenter(routeur, chemin, methode.clone(), op);
    }
    routeur
}

fn trop() -> Response {
    write_err(
        StatusCode::TOO_MANY_REQUESTS,
        "rate_limited",
        "trop de demandes, réessaie dans une minute",
    )
}

fn lien_mort() -> Response {
    write_err(
        StatusCode::NOT_FOUND,
        "invalid_code",
        "ce lien ne marche plus",
    )
}

fn propre(code: &str) -> String {
    code.trim().to_uppercase()
}

fn lecture_permise(state: &AppState, entetes: &HeaderMap) -> bool {
    let adresse = entetes
        .get_all("x-forwarded-for")
        .iter()
        .next_back()
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.rsplit(',').next())
        .map_or("", str::trim);
    let limiteur = &state.limiteurs().invitations;
    (adresse.is_empty()
        || adresse.len() > 45
        || limiteur.allow(adresse, LECTURES_PAR_ADRESSE, FENETRE))
        && limiteur.allow("", LECTURES_EN_TOUT, FENETRE)
}

async fn lire(
    State(state): State<AppState>,
    Path(code): Path<String>,
    entetes: HeaderMap,
    qui: Result<Auth, Response>,
) -> Result<Response, Response> {
    if !lecture_permise(&state, &entetes) {
        return Ok(trop());
    }
    let pool = pool(&state)?;
    let sub = qui.map(|Auth(i)| i.sub).unwrap_or_default();
    let ligne: Option<(String, String, i64, i64, String, bool, bool)> =
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT s.id::text, s.name, s.icon_version,
                (SELECT count(*) FROM server_members m WHERE m.server_id = s.id), u.pseudo,
                i.opens_access AND u.suspended_at IS NULL AND NOT EXISTS (SELECT 1 FROM users x WHERE x.keycloak_sub = $2),
                EXISTS (SELECT 1 FROM server_members m JOIN users x ON x.id = m.user_id WHERE m.server_id = s.id AND x.keycloak_sub = $2)
             FROM server_invites i JOIN servers s ON s.id = i.server_id JOIN users u ON u.id = i.created_by
             WHERE i.code = $1 AND {VIVANT}"
        )))
        .bind(propre(&code))
        .bind(&sub)
        .fetch_optional(pool)
        .await
        .map_err(bd)?;
    let Some((id, nom, icone, membres, auteur, ouvre, membre)) = ligne else {
        return Ok(lien_mort());
    };
    let mut v =
        json!({"name": nom, "icon_version": icone, "members": membres, "invited_by": auteur});
    if !sub.is_empty() {
        v["opens_access"] = json!(ouvre);
        v["server_id"] = json!(membre.then_some(id));
    }
    Ok(write_json(StatusCode::OK, &v))
}

async fn image(
    State(state): State<AppState>,
    Path(code): Path<String>,
    entetes: HeaderMap,
) -> Result<Response, Response> {
    if !lecture_permise(&state, &entetes) {
        return Ok(trop());
    }
    let ligne: Option<(Vec<u8>, String)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT s.icon, s.icon_type FROM server_invites i JOIN servers s ON s.id = i.server_id
         WHERE i.code = $1 AND s.icon IS NOT NULL AND s.icon_type IS NOT NULL AND {VIVANT}"
    )))
    .bind(propre(&code))
    .bind("")
    .fetch_optional(pool(&state)?)
    .await
    .map_err(bd)?;
    let Some((octets, genre)) = ligne else {
        return Ok(lien_mort());
    };
    let mut r = Response::new(Body::from(octets));
    let h = r.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&genre)
            .unwrap_or(HeaderValue::from_static("application/octet-stream")),
    );
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=300"),
    );
    Ok(r)
}

async fn entrer(
    State(state): State<AppState>,
    Path(code): Path<String>,
    Auth(idn): Auth,
) -> Result<Response, Response> {
    if !state
        .limiteurs()
        .demandes_acces
        .allow(&idn.sub, DEMANDES, FENETRE)
    {
        return Ok(trop());
    }
    let pool = pool(&state)?;
    let donne = || write_json(StatusCode::OK, &json!({"granted": true}));
    let demande = || {
        write_err(
            StatusCode::FORBIDDEN,
            "access_required",
            "ce lien ne donne pas l'accès : demande-le à un administrateur",
        )
    };
    let droits = state.droits_de(&idn).await.map_err(|_| indisponible())?;
    if droits.a(catalogue::ACCES) {
        return Ok(donne());
    }
    let code = propre(&code);
    let mut tx = pool.begin().await.map_err(bd)?;
    let ligne: Option<(bool, String, String)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT i.opens_access AND u.suspended_at IS NULL, u.keycloak_sub, s.name
         FROM server_invites i JOIN servers s ON s.id = i.server_id JOIN users u ON u.id = i.created_by
         WHERE i.code = $1 AND {VIVANT} FOR UPDATE OF i"
    )))
    .bind(&code)
    .bind(&idn.sub)
    .fetch_optional(&mut *tx)
    .await
    .map_err(bd)?;
    let Some((ouvre, auteur, serveur)) = ligne else {
        return Ok(lien_mort());
    };
    let connu: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM users WHERE keycloak_sub = $1)
             OR EXISTS (SELECT 1 FROM access_requests WHERE sub = $1 AND service = 'estompe' AND refused_at IS NOT NULL)",
    )
    .bind(&idn.sub)
    .fetch_one(&mut *tx)
    .await
    .map_err(bd)?;
    if !ouvre || connu {
        return Ok(demande());
    }
    let place =
        sqlx::query("INSERT INTO invite_access (code, sub) VALUES ($1, $2) ON CONFLICT DO NOTHING")
            .bind(&code)
            .bind(&idn.sub)
            .execute(&mut *tx)
            .await
            .map_err(bd)?
            .rows_affected();
    if place > 0 {
        sqlx::query("UPDATE server_invites SET uses = uses + 1 WHERE code = $1")
            .bind(&code)
            .execute(&mut *tx)
            .await
            .map_err(bd)?;
    }
    let r = state
        .permissions()
        .appeler(
            Method::POST,
            "/v1/invited-access",
            Some(&json!({"sub": idn.sub, "inviter": auteur, "server": serveur})),
        )
        .await
        .map_err(|_| indisponible())?;
    if r.get("granted") != Some(&Value::Bool(true)) {
        return Ok(demande());
    }
    tx.commit().await.map_err(bd)?;
    state.permissions().invalider(&idn.sub);
    Ok(donne())
}

pub async fn demandes_de(pool: &PgPool, sub: &str) -> Result<Value, sqlx::Error> {
    let l: Vec<(String, bool)> = sqlx::query_as(
        "SELECT service, refused_at IS NOT NULL FROM access_requests WHERE sub = $1",
    )
    .bind(sub)
    .fetch_all(pool)
    .await?;
    Ok(Value::Object(
        l.into_iter()
            .map(|(s, refusee)| (s, json!(if refusee { "refused" } else { "pending" })))
            .collect(),
    ))
}

fn nom_lisible(nom: &str) -> String {
    let n: String = nom
        .chars()
        .filter(|c| c.is_alphanumeric() || " .-_'@".contains(*c))
        .take(60)
        .collect();
    match n.trim() {
        "" => "Quelqu'un".into(),
        n => n.into(),
    }
}

async fn demander(
    State(state): State<AppState>,
    Auth(idn): Auth,
    body: Body,
) -> Result<Response, Response> {
    let e = decode(body).await?;
    let service = champ_texte(&e, "service").unwrap_or_default();
    let Some((cle, libelle, permission)) = SERVICES.into_iter().find(|(c, ..)| *c == service)
    else {
        return Ok(write_err(
            StatusCode::BAD_REQUEST,
            "bad_request",
            "service inconnu",
        ));
    };
    if !state
        .limiteurs()
        .demandes_acces
        .allow(&idn.sub, DEMANDES, FENETRE)
    {
        return Ok(trop());
    }
    let etat = |e: &str| write_json(StatusCode::OK, &json!({"state": e}));
    let droits = state.droits_de(&idn).await.map_err(|_| indisponible())?;
    if droits.a(permission) {
        return Ok(etat("granted"));
    }
    let pool = pool(&state)?;
    let compte = users::user_by_sub(pool, &idn.sub).await.map_err(bd)?;
    if compte.as_ref().is_some_and(|u| u.suspended) {
        return Ok(write_err(
            StatusCode::FORBIDDEN,
            "suspended",
            "compte suspendu",
        ));
    }
    let nom = compte.map_or_else(|| nom_lisible(&idn.username), |u| u.pseudo);
    let nouvelle = sqlx::query(
        "INSERT INTO access_requests (sub, service, name) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
    )
    .bind(&idn.sub)
    .bind(cle)
    .bind(&nom)
    .execute(pool)
    .await
    .map_err(bd)?
    .rows_affected()
        > 0;
    if nouvelle {
        tokio::spawn(async move {
            prevenir(
                &state,
                &format!("{nom} demande l'accès à {libelle}. Tu peux répondre dans Administration, Accès."),
            )
            .await;
        });
        return Ok(etat("pending"));
    }
    let refusee: bool = sqlx::query_scalar(
        "SELECT refused_at IS NOT NULL FROM access_requests WHERE sub = $1 AND service = $2",
    )
    .bind(&idn.sub)
    .bind(cle)
    .fetch_one(pool)
    .await
    .map_err(bd)?;
    Ok(etat(if refusee { "refused" } else { "pending" }))
}

pub async fn prevenir(state: &AppState, texte: &str) -> usize {
    let Ok(pool) = state.pool() else { return 0 };
    let Ok(r) = state
        .permissions()
        .appeler(Method::GET, "/v1/administrators", None)
        .await
    else {
        tracing::warn!("administrateurs non prévenus : aegis injoignable");
        return 0;
    };
    let ids: Vec<String> = sqlx::query_scalar(
        "SELECT id::text FROM users WHERE keycloak_sub = ANY($1) AND suspended_at IS NULL",
    )
    .bind(textes(&r, "subs"))
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    let mut prevenus = 0;
    for id in ids {
        match ecrire_bot(state, pool, &id, texte).await {
            Ok(()) => prevenus += 1,
            Err(e) => tracing::warn!("administrateur non prévenu : {e}"),
        }
    }
    prevenus
}

pub fn textes(o: &Map<String, Value>, cle: &str) -> Vec<String> {
    o.get(cle)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect()
}

async fn autorises(
    state: &AppState,
    subs: &[&str],
    permission: &str,
) -> Result<Vec<String>, Indisponible> {
    let mut l = Vec::new();
    for lot in subs.chunks(500) {
        let r = state
            .permissions()
            .appeler(
                Method::POST,
                "/v1/check/batch",
                Some(&json!({"subs": lot, "permission": permission})),
            )
            .await?;
        l.extend(textes(&r, "allowed"));
    }
    Ok(l)
}

async fn demandes(State(state): State<AppState>, _: AdminAcces) -> Result<Response, Response> {
    let pool = pool(&state)?;
    let l: Vec<(String, String, String, String, String, Option<String>)> =
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT d.id::text, d.sub, d.service, coalesce(u.pseudo, d.name), {}, u.id::text
             FROM access_requests d LEFT JOIN users u ON u.keycloak_sub = d.sub
             WHERE d.refused_at IS NULL AND u.suspended_at IS NULL ORDER BY d.created_at LIMIT 200",
            horodatage("d.created_at")
        )))
        .fetch_all(pool)
        .await
        .map_err(bd)?;
    let mut faites: HashMap<&str, Vec<String>> = HashMap::new();
    for (cle, _, permission) in SERVICES {
        let subs: Vec<&str> = l
            .iter()
            .filter(|d| d.2 == cle)
            .map(|d| d.1.as_str())
            .collect();
        if !subs.is_empty() {
            let ok = autorises(&state, &subs, permission)
                .await
                .map_err(|_| indisponible())?;
            faites.insert(cle, ok);
        }
    }
    let (reglees, ouvertes): (Vec<_>, Vec<_>) = l
        .iter()
        .partition(|d| faites.get(d.2.as_str()).is_some_and(|f| f.contains(&d.1)));
    if !reglees.is_empty() {
        sqlx::query("DELETE FROM access_requests WHERE id::text = ANY($1)")
            .bind(reglees.iter().map(|d| d.0.clone()).collect::<Vec<_>>())
            .execute(pool)
            .await
            .map_err(bd)?;
    }
    let v: Vec<Value> = ouvertes
        .into_iter()
        .map(|(id, sub, service, nom, le, user)| {
            let permission = SERVICES.iter().find(|(c, ..)| c == service).map(|s| s.2);
            json!({"id": id, "sub": sub, "service": service, "permission": permission, "name": nom, "created_at": rfc3339(le), "user_id": user})
        })
        .collect();
    Ok(write_json(StatusCode::OK, &Value::Array(v)))
}

async fn refuser(
    State(state): State<AppState>,
    AdminAcces(idn): AdminAcces,
    Path(id): Path<String>,
) -> Result<Response, Response> {
    let absente = || non_trouve("demande introuvable");
    if !uuid_valide(&id) {
        return Ok(absente());
    }
    let pool = pool(&state)?;
    let ligne: Option<(String, String)> = sqlx::query_as(
        "UPDATE access_requests SET refused_at = now() WHERE id = $1::uuid AND refused_at IS NULL RETURNING name, service",
    )
    .bind(&id)
    .fetch_optional(pool)
    .await
    .map_err(bd)?;
    let Some((nom, service)) = ligne else {
        return Ok(absente());
    };
    let libelle = SERVICES
        .iter()
        .find(|(c, ..)| *c == service)
        .map_or("", |s| s.1);
    journaliser(
        pool,
        &idn.sub,
        "demande d'accès refusée",
        &format!("{nom}, {libelle}"),
    )
    .await;
    Ok(sans_contenu())
}

#[cfg(test)]
mod tests {
    use std::{
        collections::BTreeSet,
        sync::{Arc, Mutex},
    };

    use axum::{
        body::to_bytes,
        http::{HeaderMap, Request, StatusCode},
    };
    use serde_json::{Value, json};
    use tower::ServiceExt;

    use super::{LECTURES_PAR_ADRESSE, nom_lisible};
    use crate::{
        servers::tests::{Env, appel, env_avec, invitation_de, membre, serveur},
        testutil,
    };

    type Comptes = Arc<Mutex<BTreeSet<String>>>;

    struct Banc {
        e: Env,
        dedans: Comptes,
        admins: Comptes,
        demandes: Arc<Mutex<Vec<Value>>>,
    }

    fn comptes(l: &[&str]) -> Comptes {
        Arc::new(Mutex::new(l.iter().map(|n| format!("sub-{n}")).collect()))
    }

    async fn banc() -> Option<Banc> {
        let dedans = comptes(&["root", "bob"]);
        let admins = comptes(&["root"]);
        let demandes: Arc<Mutex<Vec<Value>>> = Arc::default();
        let (d, a, l) = (dedans.clone(), admins.clone(), demandes.clone());
        let e = env_avec(move |r| {
            let corps: Value = serde_json::from_slice(&r.corps).unwrap_or_default();
            let ok = |v: Value| (200, v.to_string().into_bytes());
            match r.chemin.as_str() {
                "/v1/invited-access" => {
                    l.lock().unwrap().push(corps.clone());
                    let donne = a
                        .lock()
                        .unwrap()
                        .contains(corps["inviter"].as_str().unwrap());
                    if donne {
                        d.lock()
                            .unwrap()
                            .insert(corps["sub"].as_str().unwrap().into());
                    }
                    ok(json!({"granted": donne}))
                }
                "/v1/administrators" => ok(json!({"subs": *a.lock().unwrap()})),
                "/v1/check/batch" => {
                    let subs = d.lock().unwrap();
                    let vus: Vec<&Value> = corps["subs"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|s| {
                            corps["permission"] == "estompe:access"
                                && subs.contains(s.as_str().unwrap())
                        })
                        .collect();
                    ok(json!({"allowed": vus}))
                }
                _ => testutil::reponse_droits(r, |sub, p| match p {
                    "aegis:admin" => a.lock().unwrap().contains(sub),
                    _ if p.contains("admin") => false,
                    _ => d.lock().unwrap().contains(sub),
                }),
            }
        })
        .await?;
        membre(&e, "root").await;
        membre(&e, "bob").await;
        Some(Banc {
            e,
            dedans,
            admins,
            demandes,
        })
    }

    async fn public(b: &Banc, chemin: &str, adresse: &str) -> (StatusCode, HeaderMap, Vec<u8>) {
        let r = Request::builder()
            .uri(chemin)
            .header("x-forwarded-for", format!("10.0.0.1, {adresse}"))
            .body(axum::body::Body::empty())
            .unwrap();
        let rep = b.e.app.clone().oneshot(r).await.unwrap();
        let (p, corps) = rep.into_parts();
        (
            p.status,
            p.headers,
            to_bytes(corps, 1 << 20).await.unwrap().to_vec(),
        )
    }

    async fn sql(b: &Banc, q: &str) {
        sqlx::raw_sql(sqlx::AssertSqlSafe(q.to_string()))
            .execute(b.e.state.pool().ok().unwrap())
            .await
            .unwrap();
    }

    async fn entrer(b: &Banc, qui: &str, code: &str) -> (StatusCode, Value) {
        b.e.state.permissions().vider();
        appel(
            &b.e,
            qui,
            "POST",
            &format!("/server-invites/{code}/access"),
            None,
        )
        .await
    }

    async fn utilisations(b: &Banc, code: &str) -> i32 {
        sqlx::query_scalar("SELECT uses FROM server_invites WHERE code=$1")
            .bind(code)
            .fetch_one(b.e.state.pool().ok().unwrap())
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn une_alerte_de_sentinelle_arrive_aux_administrateurs() {
        let Some(b) = banc().await else { return };
        let envoyer = |jeton: &'static str, corps: &'static str| {
            let app = b.e.app.clone();
            async move {
                let r = Request::post("/internal/sentinelle/alertes")
                    .header("authorization", format!("Bearer {jeton}"))
                    .header("content-type", "application/json")
                    .body(axum::body::Body::from(corps))
                    .unwrap();
                app.oneshot(r).await.unwrap().status()
            }
        };
        let corps = r#"{"text":"Compte sub-bob attaqué","accounts":["sub-bob"]}"#;
        assert_eq!(envoyer("faux", corps).await, StatusCode::UNAUTHORIZED);
        assert_eq!(
            envoyer("jeton-sentinelle", r#"{"text":" "}"#).await,
            StatusCode::BAD_REQUEST
        );
        assert_eq!(envoyer("jeton-sentinelle", corps).await, StatusCode::OK);
        let recus: Vec<(String, String)> = sqlx::query_as(
            "SELECT m.content, u.pseudo FROM messages m JOIN dm_conversations d ON d.id = m.dm_id
             JOIN users u ON u.id IN (d.user_a, d.user_b) AND u.id <> m.author_id",
        )
        .fetch_all(b.e.state.pool().ok().unwrap())
        .await
        .unwrap();
        assert_eq!(
            recus,
            [("Compte bob attaqué".to_string(), "root".to_string())]
        );
        b.admins.lock().unwrap().clear();
        assert_eq!(
            envoyer("jeton-sentinelle", corps).await,
            StatusCode::SERVICE_UNAVAILABLE
        );
    }

    #[tokio::test]
    async fn le_lien_d_un_administrateur_ouvre_plbls_une_fois_par_utilisation() {
        let Some(b) = banc().await else { return };
        let sid = serveur(&b.e, "La Bande", "root").await;
        let code = invitation_de(&b.e, "root", &sid, r#"{"max_uses":1}"#).await;
        let (s, v) = appel(
            &b.e,
            "nina",
            "GET",
            &format!("/server-invites/{code}"),
            None,
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(
            (&v["opens_access"], &v["server_id"]),
            (&json!(true), &Value::Null)
        );

        assert_eq!(
            entrer(&b, "nina", &code).await,
            (StatusCode::OK, json!({"granted": true}))
        );
        assert_eq!(
            b.demandes.lock().unwrap().as_slice(),
            [json!({"sub": "sub-nina", "inviter": "sub-root", "server": "La Bande"})]
        );
        assert_eq!(utilisations(&b, &code).await, 1);
        assert_eq!(entrer(&b, "nina", &code).await.0, StatusCode::OK);
        assert_eq!(utilisations(&b, &code).await, 1, "deux clics");
        let (s, _) = entrer(&b, "omar", &code).await;
        assert_eq!(s, StatusCode::NOT_FOUND, "lien épuisé");

        let (s, _) = appel(
            &b.e,
            "nina",
            "POST",
            "/activate",
            Some(r#"{"pseudo":"nina"}"#),
        )
        .await;
        assert_eq!(s, StatusCode::CREATED);
        let (s, _) = appel(
            &b.e,
            "nina",
            "GET",
            &format!("/server-invites/{code}"),
            None,
        )
        .await;
        assert_eq!(s, StatusCode::OK, "place gardée");
        let lien = format!("/server-invites/{code}/join");
        assert_eq!(
            appel(&b.e, "nina", "POST", &lien, None).await.0,
            StatusCode::OK
        );
        assert_eq!(utilisations(&b, &code).await, 1);
        assert_eq!(
            appel(&b.e, "bob", "POST", &lien, None).await.0,
            StatusCode::NOT_FOUND
        );
        appel(&b.e, "nina", "POST", &format!("/servers/{sid}/leave"), None).await;
        assert_eq!(
            appel(&b.e, "nina", "POST", &lien, None).await.0,
            StatusCode::NOT_FOUND,
            "la place gardée ne sert qu'une fois"
        );
    }

    #[tokio::test]
    async fn les_autres_liens_n_ouvrent_pas_plbls() {
        let Some(b) = banc().await else { return };
        let de_bob = serveur(&b.e, "Chez Bob", "bob").await;
        let ordinaire = invitation_de(&b.e, "bob", &de_bob, "").await;
        let refus = |r: (StatusCode, Value)| (r.0, r.1["error"].as_str().unwrap().to_string());
        let demande = (StatusCode::FORBIDDEN, "access_required".to_string());
        let mort = (StatusCode::NOT_FOUND, "invalid_code".to_string());
        assert_eq!(
            refus(entrer(&b, "nina", &ordinaire).await),
            demande,
            "membre ordinaire"
        );

        b.admins.lock().unwrap().insert("sub-bob".into());
        assert_eq!(
            refus(entrer(&b, "nina", &ordinaire).await),
            demande,
            "lien d'avant que son auteur soit administrateur"
        );
        assert!(
            b.demandes.lock().unwrap().is_empty(),
            "aegis n'est pas appelé"
        );
        b.e.state.permissions().vider();
        let admin = invitation_de(&b.e, "bob", &de_bob, "").await;
        b.admins.lock().unwrap().remove("sub-bob");
        assert_eq!(
            refus(entrer(&b, "nina", &admin).await),
            demande,
            "ancien administrateur"
        );
        assert_eq!(utilisations(&b, &admin).await, 0);

        let sid = serveur(&b.e, "La Bande", "root").await;
        let code = invitation_de(&b.e, "root", &sid, "").await;
        membre(&b.e, "mallory").await;
        assert_eq!(
            refus(entrer(&b, "mallory", &code).await),
            demande,
            "compte déjà actif"
        );
        sql(
            &b,
            "UPDATE users SET suspended_at = now() WHERE pseudo = 'mallory'",
        )
        .await;
        assert_eq!(
            refus(entrer(&b, "mallory", &code).await),
            demande,
            "compte suspendu"
        );
        sql(
            &b,
            "UPDATE users SET suspended_at = now() WHERE pseudo = 'root'",
        )
        .await;
        assert_eq!(
            refus(entrer(&b, "nina", &code).await),
            demande,
            "auteur suspendu"
        );
        sql(
            &b,
            "UPDATE users SET suspended_at = NULL WHERE pseudo = 'root'",
        )
        .await;

        sql(&b, "INSERT INTO access_requests (sub, service, name, refused_at) VALUES ('sub-omar', 'estompe', 'omar', now())").await;
        assert_eq!(
            refus(entrer(&b, "omar", &code).await),
            demande,
            "demande refusée"
        );

        for etat in [
            "expires_at = now() - interval '1 second'",
            "expires_at = NULL, max_uses = 1, uses = 1",
            "max_uses = NULL, revoked_at = now()",
        ] {
            sql(
                &b,
                &format!("UPDATE server_invites SET {etat} WHERE code = '{code}'"),
            )
            .await;
            assert_eq!(refus(entrer(&b, "nina", &code).await), mort, "{etat}");
            let (s, _, _) = public(&b, &format!("/server-invites/{code}"), "1.1.1.1").await;
            assert_eq!(s, StatusCode::NOT_FOUND, "{etat}");
        }
        assert_eq!(refus(entrer(&b, "nina", "AAAAA-AAAAA").await), mort);
        assert!(!b.dedans.lock().unwrap().contains("sub-nina"));
    }

    #[tokio::test]
    async fn lecture_publique_reduite_et_limitee() {
        let Some(b) = banc().await else { return };
        let sid = serveur(&b.e, "La Bande", "root").await;
        let code = invitation_de(&b.e, "root", &sid, "").await;
        let lien = format!("/server-invites/{}", code.to_lowercase());
        let (s, _, corps) = public(&b, &lien, "1.1.1.1").await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(
            serde_json::from_slice::<Value>(&corps).unwrap(),
            json!({"name": "La Bande", "icon_version": 0, "members": 1, "invited_by": "root"})
        );
        let (s, _, _) = public(&b, &format!("{lien}/icon"), "1.1.1.1").await;
        assert_eq!(s, StatusCode::NOT_FOUND);
        sql(
            &b,
            "UPDATE servers SET icon = '\\x0102', icon_type = 'image/png', icon_version = 1",
        )
        .await;
        let (s, h, corps) = public(&b, &format!("{lien}/icon"), "1.1.1.1").await;
        assert_eq!((s, corps), (StatusCode::OK, vec![1, 2]));
        assert_eq!(h["content-type"], "image/png");
        assert_eq!(h["x-content-type-options"], "nosniff");

        let (_, v) = appel(&b.e, "root", "GET", &lien, None).await;
        assert_eq!(v["server_id"], json!(sid));
        assert_eq!(v["opens_access"], false);

        for _ in 3..LECTURES_PAR_ADRESSE {
            public(&b, &lien, "1.1.1.1").await;
        }
        let (s, _, _) = public(&b, &lien, "1.1.1.1").await;
        assert_eq!(s, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(public(&b, &lien, "2.2.2.2").await.0, StatusCode::OK);
    }

    #[tokio::test]
    async fn demander_l_acces_previent_et_attend_une_reponse() {
        let Some(b) = banc().await else { return };
        let demander = async |qui: &str, service: &str| {
            appel(
                &b.e,
                qui,
                "POST",
                "/me/access-requests",
                Some(&json!({"service": service}).to_string()),
            )
            .await
        };
        assert_eq!(demander("nina", "autre").await.0, StatusCode::BAD_REQUEST);
        assert_eq!(demander("nina", "estompe").await.1["state"], "pending");
        assert_eq!(demander("nina", "estompe").await.1["state"], "pending");
        assert_eq!(demander("bob", "estompe").await.1["state"], "granted");
        let (_, me) = appel(&b.e, "nina", "GET", "/me", None).await;
        assert_eq!(me["access_requests"], json!({"estompe": "pending"}));
        assert_eq!(me["account_name"], "nina");

        let pool = b.e.state.pool().ok().unwrap();
        let mut messages = Vec::new();
        for _ in 0..100 {
            messages = sqlx::query_scalar::<_, String>("SELECT content FROM messages")
                .fetch_all(pool)
                .await
                .unwrap();
            if !messages.is_empty() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        assert_eq!(
            messages,
            ["nina demande l'accès à Plbls. Tu peux répondre dans Administration, Accès."]
        );

        assert_eq!(
            appel(&b.e, "bob", "GET", "/admin/acces/requests", None)
                .await
                .0,
            StatusCode::FORBIDDEN
        );
        let (s, l) = appel(&b.e, "root", "GET", "/admin/acces/requests", None).await;
        assert_eq!((s, l.as_array().unwrap().len()), (StatusCode::OK, 1), "{l}");
        assert_eq!(
            (&l[0]["name"], &l[0]["service"], &l[0]["sub"]),
            (&json!("nina"), &json!("estompe"), &json!("sub-nina"))
        );
        let lien = format!("/admin/acces/requests/{}", l[0]["id"].as_str().unwrap());
        assert_eq!(
            appel(&b.e, "bob", "DELETE", &lien, None).await.0,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            appel(&b.e, "root", "DELETE", &lien, None).await.0,
            StatusCode::NO_CONTENT
        );
        assert_eq!(
            appel(&b.e, "root", "DELETE", &lien, None).await.0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(demander("nina", "estompe").await.1["state"], "refused");

        demander("omar", "estompe").await;
        b.dedans.lock().unwrap().insert("sub-omar".into());
        let (_, l) = appel(&b.e, "root", "GET", "/admin/acces/requests", None).await;
        assert_eq!(l, json!([]), "accès donné : la demande est réglée");

        membre(&b.e, "mallory").await;
        sql(
            &b,
            "UPDATE users SET suspended_at = now() WHERE pseudo = 'mallory'",
        )
        .await;
        assert_eq!(
            demander("mallory", "estompe").await.0,
            StatusCode::FORBIDDEN
        );
        for _ in 0..super::DEMANDES {
            demander("nina", "estompe").await;
        }
        assert_eq!(
            demander("nina", "estompe").await.0,
            StatusCode::TOO_MANY_REQUESTS
        );
    }

    #[test]
    fn noms_sans_mise_en_forme() {
        assert_eq!(nom_lisible("théo.marchand"), "théo.marchand");
        assert_eq!(nom_lisible("**x** https://a/b\n"), "x httpsab");
        assert_eq!(nom_lisible("***"), "Quelqu'un");
    }
}
