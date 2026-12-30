use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use rand::RngExt;
use serde::Deserialize;
use serde_json::json;
use subtle::ConstantTimeEq;

use crate::AppState;
use crate::auth::{self, AuthError};
use crate::courriel::adresse_valide;
use crate::oidc::ChangementEmail;
use crate::routes::{cles, otp, secours};
use crate::session::{self, CODE_TTL, DemandeEmail};

const FENETRE_MOT_DE_PASSE: u64 = 900;
const FENETRE_ENVOIS: u64 = 3600;
const CONNEXION_RECENTE: u64 = 600;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/auth/account", get(lire))
        .route("/auth/account/password", post(mot_de_passe))
        .route("/auth/account/email", post(demander_email))
        .route("/auth/account/email/confirm", post(confirmer_email))
        .route("/auth/account/otp", post(otp::demander))
        .route("/auth/account/otp/confirm", post(otp::confirmer))
        .route("/auth/account/otp/remove", post(otp::retirer))
        .route("/auth/account/recovery-codes", post(secours::refaire))
        .route("/auth/account/passkey", post(cles::demander))
        .route("/auth/account/passkey/confirm", post(cles::confirmer))
        .route("/auth/account/passkey/remove", post(cles::retirer))
}

pub(super) const OTP: &str = "otp";
const EXPIRE: Refus = Refus(
    StatusCode::GONE,
    "code_expired",
    "Ce code a expiré. Demandes-en un nouveau.",
);

pub(super) struct Refus(pub StatusCode, pub &'static str, pub &'static str);

impl IntoResponse for Refus {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1, "message": self.2 }))).into_response()
    }
}

pub(super) fn panne(quoi: &str, e: impl std::fmt::Display) -> Refus {
    tracing::error!("{quoi}: {e:#}");
    Refus(
        StatusCode::BAD_GATEWAY,
        "unavailable",
        "Le service des comptes ne répond pas. Réessaie dans un moment.",
    )
}

pub(super) struct Connecte {
    pub id: String,
    session: Option<String>,
    pub recent: bool,
}

pub(super) async fn connecte(
    state: &AppState,
    headers: &HeaderMap,
    methode: Method,
) -> Result<Connecte, Refus> {
    let a = auth::authenticate(state, headers)
        .await
        .map_err(|e| match e {
            AuthError::Unauthenticated => Refus(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
                "Reconnecte-toi.",
            ),
            AuthError::Unavailable => Refus(
                StatusCode::SERVICE_UNAVAILABLE,
                "unavailable",
                "Le service des comptes ne répond pas. Réessaie dans un moment.",
            ),
        })?;
    if !auth::csrf_ok(state, headers, &methode, a.sid.is_some()) {
        return Err(Refus(
            StatusCode::FORBIDDEN,
            "origin",
            "Origine non autorisée.",
        ));
    }
    let claims = state
        .oidc
        .verify_access_token(&a.access_token)
        .await
        .map_err(|e| panne("jeton du compte", e))?;
    Ok(Connecte {
        id: claims.sub,
        recent: claims
            .auth_time
            .is_some_and(|t| t + CONNEXION_RECENTE > session::now()),
        session: claims.sid,
    })
}

async fn limiter(
    state: &AppState,
    cle: String,
    max: u64,
    fenetre: u64,
    message: &'static str,
) -> Result<(), Refus> {
    match state.store.hit(&cle, max, fenetre).await {
        Ok(true) => Ok(()),
        Ok(false) => Err(Refus(
            StatusCode::TOO_MANY_REQUESTS,
            "too_many_attempts",
            message,
        )),
        Err(e) => Err(panne("redis", e)),
    }
}

pub(super) async fn moyens(state: &AppState, id: &str) -> Result<Vec<serde_json::Value>, Refus> {
    state
        .oidc
        .moyens(id)
        .await
        .map_err(|e| panne("moyens de connexion", e))
}

#[derive(Deserialize)]
pub(super) struct Preuve {
    current_password: String,
    #[serde(default)]
    otp: Option<String>,
}

impl Preuve {
    fn code(&self) -> Option<&str> {
        self.otp.as_deref().map(str::trim).filter(|o| !o.is_empty())
    }

    pub fn avec_code(&self) -> bool {
        self.code().is_some()
    }
}

pub(super) async fn prouver(
    state: &AppState,
    id: &str,
    preuve: &Preuve,
) -> Result<serde_json::Value, Refus> {
    let compte = state
        .oidc
        .compte(id)
        .await
        .map_err(|e| panne("lecture du compte", e))?;
    limiter(
        state,
        format!("mdp:{id}"),
        state.settings.comptes.essais_mot_de_passe,
        FENETRE_MOT_DE_PASSE,
        "Trop d’essais. Réessaie dans un quart d’heure.",
    )
    .await?;
    let identifiant = compte["username"].as_str().unwrap_or_default();
    let otp = preuve.code();
    match state
        .oidc
        .mot_de_passe_juste(identifiant, &preuve.current_password, otp)
        .await
    {
        Ok(true) => Ok(compte),
        Ok(false) if otp.is_some() => Err(Refus(
            StatusCode::FORBIDDEN,
            "wrong_password",
            "Le mot de passe actuel ou le code de double authentification est incorrect.",
        )),
        Ok(false) => Err(Refus(
            StatusCode::FORBIDDEN,
            "wrong_password",
            "Le mot de passe actuel est incorrect.",
        )),
        Err(e) => Err(panne("mot de passe actuel", e)),
    }
}

async fn lire(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, Refus> {
    let moi = connecte(&state, &headers, Method::GET).await?;
    let compte = state
        .oidc
        .compte(&moi.id)
        .await
        .map_err(|e| panne("lecture du compte", e))?;
    let moyens = moyens(&state, &moi.id).await?;
    let otp = moyens.iter().any(|m| m["type"] == OTP);
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({
            "email": compte["email"].as_str().unwrap_or_default(),
            "email_editable": state.courriel.is_some(),
            "password_length": {
                "min": state.settings.comptes.mot_de_passe_min,
                "max": state.settings.comptes.mot_de_passe_max,
            },
            "otp": otp,
            "recent_login": moi.recent,
            "recovery_codes": secours::restants(&moyens),
            "passkeys": cles::liste(&state, &moi.id, &moyens),
        })),
    )
        .into_response())
}

#[derive(Deserialize)]
struct NouveauMotDePasse {
    #[serde(flatten)]
    preuve: Preuve,
    new_password: String,
}

async fn mot_de_passe(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(corps): Json<NouveauMotDePasse>,
) -> Result<Response, Refus> {
    let moi = connecte(&state, &headers, Method::POST).await?;
    let longueur = corps.new_password.chars().count();
    if longueur < state.settings.comptes.mot_de_passe_min {
        return Err(Refus(
            StatusCode::BAD_REQUEST,
            "password_too_short",
            "Le nouveau mot de passe est trop court.",
        ));
    }
    if longueur > state.settings.comptes.mot_de_passe_max {
        return Err(Refus(
            StatusCode::BAD_REQUEST,
            "password_too_long",
            "Le nouveau mot de passe est trop long.",
        ));
    }
    prouver(&state, &moi.id, &corps.preuve).await?;
    match state
        .oidc
        .changer_mot_de_passe(&moi.id, &corps.new_password)
        .await
    {
        Ok(true) => {}
        Ok(false) => {
            return Err(Refus(
                StatusCode::BAD_REQUEST,
                "password_refused",
                "Ce mot de passe est refusé : choisis-en un plus long ou plus varié.",
            ));
        }
        Err(e) => return Err(panne("changement de mot de passe", e)),
    }
    tracing::info!(user = %moi.id, "mot de passe changé");
    let fermees = state
        .oidc
        .fermer_autres_sessions(&moi.id, moi.session.as_deref())
        .await
        .inspect_err(|e| tracing::error!("fermeture des autres sessions: {e:#}"))
        .is_ok();
    Ok(Json(json!({ "other_sessions_closed": fermees })).into_response())
}

#[derive(Deserialize)]
struct NouvelEmail {
    #[serde(flatten)]
    preuve: Preuve,
    email: String,
}

async fn demander_email(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(corps): Json<NouvelEmail>,
) -> Result<StatusCode, Refus> {
    let moi = connecte(&state, &headers, Method::POST).await?;
    let Some(courriel) = &state.courriel else {
        return Err(Refus(
            StatusCode::SERVICE_UNAVAILABLE,
            "email_disabled",
            "Le changement d’adresse n’est pas disponible pour le moment.",
        ));
    };
    let Some(email) = adresse_valide(&corps.email) else {
        return Err(Refus(
            StatusCode::BAD_REQUEST,
            "email_invalid",
            "Cette adresse e-mail n’est pas valide.",
        ));
    };
    let compte = state
        .oidc
        .compte(&moi.id)
        .await
        .map_err(|e| panne("lecture du compte", e))?;
    if compte["email"]
        .as_str()
        .is_some_and(|e| e.eq_ignore_ascii_case(&email))
    {
        return Err(Refus(
            StatusCode::BAD_REQUEST,
            "email_unchanged",
            "C’est déjà ton adresse e-mail.",
        ));
    }
    prouver(&state, &moi.id, &corps.preuve).await?;
    limiter(
        &state,
        format!("envoi:{}", moi.id),
        state.settings.comptes.envois_code,
        FENETRE_ENVOIS,
        "Trop de codes demandés. Réessaie dans une heure.",
    )
    .await?;
    let demande = DemandeEmail {
        id: session::random_token(12),
        code: format!("{:06}", rand::rng().random_range(0..1_000_000)),
        email,
    };
    state
        .store
        .put_demande(&format!("email:{}", moi.id), &demande)
        .await
        .map_err(|e| panne("redis", e))?;
    if let Err(e) = courriel.envoyer_code(&demande.email, &demande.code).await {
        tracing::error!("envoi du code: {e:#}");
        return Err(Refus(
            StatusCode::BAD_GATEWAY,
            "email_not_sent",
            "Le code n’a pas pu être envoyé à cette adresse. Vérifie-la ou réessaie plus tard.",
        ));
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Code {
    code: String,
}

async fn confirmer_email(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(corps): Json<Code>,
) -> Result<Response, Refus> {
    let moi = connecte(&state, &headers, Method::POST).await?;
    let demande = state
        .store
        .get_demande::<DemandeEmail>(&format!("email:{}", moi.id))
        .await
        .map_err(|e| panne("redis", e))?
        .ok_or(EXPIRE)?;
    limiter(
        &state,
        format!("code:{}", demande.id),
        state.settings.comptes.essais_code,
        CODE_TTL,
        "Trop d’essais. Demande un nouveau code.",
    )
    .await?;
    if !bool::from(corps.code.trim().as_bytes().ct_eq(demande.code.as_bytes())) {
        return Err(Refus(
            StatusCode::BAD_REQUEST,
            "code_wrong",
            "Ce code est incorrect.",
        ));
    }
    let resultat = state
        .oidc
        .changer_email(&moi.id, &demande.email)
        .await
        .map_err(|e| panne("changement d'adresse e-mail", e))?;
    state
        .store
        .delete_demande(&format!("email:{}", moi.id))
        .await
        .map_err(|e| panne("redis", e))?;
    match resultat {
        ChangementEmail::Fait => {
            tracing::info!(user = %moi.id, "adresse e-mail changée");
            Ok(Json(json!({ "email": demande.email })).into_response())
        }
        ChangementEmail::DejaPrise => Err(Refus(
            StatusCode::CONFLICT,
            "email_taken",
            "Cette adresse est déjà utilisée par un autre compte.",
        )),
        ChangementEmail::Refuse => Err(Refus(
            StatusCode::BAD_REQUEST,
            "email_refused",
            "Cette adresse est refusée. Les adresses jetables ne sont pas acceptées.",
        )),
    }
}

#[cfg(test)]
pub(super) mod tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use serde_json::{Value, json};

    use crate::AppState;
    use crate::session;
    use crate::testutil::{
        AUDIENCE, COOKIE, FauxKeycloak, appeler, boite_mail, etat, session_de_test,
    };

    pub async fn vider(state: &AppState) {
        let url = &state.settings.redis.url;
        let mut c = redis::Client::open(url.as_str())
            .unwrap()
            .get_connection_manager()
            .await
            .unwrap();
        let _: () = redis::cmd("DEL")
            .arg(&[
                "rl:mdp:u1",
                "rl:envoi:u1",
                "email:u1",
                "otp:u1",
                "cle:u1",
                "cle-preuve:u1",
            ])
            .query_async(&mut c)
            .await
            .unwrap();
    }

    pub static SEUL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    pub async fn envoyer(
        state: &AppState,
        kc: &FauxKeycloak,
        chemin: &str,
        corps: Value,
    ) -> (u16, Value) {
        let jeton = kc.signer(AUDIENCE, None, session::now() + 300);
        let r = Request::post(chemin)
            .header("authorization", format!("Bearer {jeton}"))
            .header("content-type", "application/json")
            .body(Body::from(corps.to_string()))
            .unwrap();
        let r = appeler(state, r).await;
        (
            r.statut.as_u16(),
            serde_json::from_str(&r.corps).unwrap_or_default(),
        )
    }

    #[tokio::test]
    async fn mot_de_passe_change_et_autres_sessions_fermees() {
        let _seul = SEUL.lock().await;
        let Some((state, kc)) = etat().await else {
            return;
        };
        vider(&state).await;
        let changer = async |actuel: &str, nouveau: &str| {
            envoyer(
                &state,
                &kc,
                "/auth/account/password",
                json!({ "current_password": actuel, "new_password": nouveau }),
            )
            .await
        };
        let (s, v) = changer("ancien-mdp", "court").await;
        assert_eq!((s, v["error"].as_str()), (400, Some("password_too_short")));
        let (s, v) = changer("faux", "nouveau-mdp").await;
        assert_eq!((s, v["error"].as_str()), (403, Some("wrong_password")));
        let (s, v) = changer("ancien-mdp", "refuse-moi").await;
        assert_eq!((s, v["error"].as_str()), (400, Some("password_refused")));
        assert_eq!(kc.compte().mot_de_passe, "ancien-mdp");
        assert_eq!(kc.compte().sessions.len(), 3);

        let (s, v) = changer("ancien-mdp", "nouveau-mdp").await;
        assert_eq!((s, v), (200, json!({ "other_sessions_closed": true })));
        assert_eq!(kc.compte().mot_de_passe, "nouveau-mdp");
        assert_eq!(
            kc.compte().sessions,
            ["s1"],
            "la session courante est gardée"
        );
        assert_eq!(kc.revocations(), 2, "sessions de vérification fermées");

        for _ in 0..7 {
            assert_eq!(changer("faux", "autre-mdp-x").await.0, 403);
        }
        assert_eq!(changer("nouveau-mdp", "autre-mdp-x").await.0, 429);
        assert_eq!(kc.compte().mot_de_passe, "nouveau-mdp");
    }

    #[tokio::test]
    async fn double_authentification_demandee() {
        let _seul = SEUL.lock().await;
        let Some((state, kc)) = etat().await else {
            return;
        };
        vider(&state).await;
        kc.compte().otp = Some("123456".into());
        let mut corps = json!({ "current_password": "ancien-mdp", "new_password": "nouveau-mdp" });
        assert_eq!(
            envoyer(&state, &kc, "/auth/account/password", corps.clone())
                .await
                .0,
            403
        );
        corps["otp"] = " 123456 ".into();
        assert_eq!(
            envoyer(&state, &kc, "/auth/account/password", corps)
                .await
                .0,
            200
        );
    }

    #[tokio::test]
    async fn par_cookie_origine_exigee_et_compte_lu() {
        let _seul = SEUL.lock().await;
        let Some((state, kc)) = etat().await else {
            return;
        };
        vider(&state).await;
        let sid = session::random_token(32);
        let mut s = session_de_test(session::now() + 300);
        s.access_token = kc.signer(AUDIENCE, None, session::now() + 300);
        state.store.put_session(&sid, &s, 60).await.unwrap();
        let requete = |methode: &str, chemin: &str, origine: Option<&str>| {
            let mut r = Request::builder()
                .method(methode)
                .uri(chemin)
                .header("cookie", format!("{COOKIE}={sid}"))
                .header("content-type", "application/json");
            if let Some(o) = origine {
                r = r.header("origin", o);
            }
            r.body(Body::from(
                r#"{"current_password":"ancien-mdp","new_password":"nouveau-mdp"}"#,
            ))
            .unwrap()
        };
        for origine in [None, Some("https://evil.example")] {
            let r = appeler(&state, requete("POST", "/auth/account/password", origine)).await;
            assert_eq!(r.statut, StatusCode::FORBIDDEN);
        }
        assert_eq!(kc.compte().mot_de_passe, "ancien-mdp");
        let r = appeler(
            &state,
            requete(
                "POST",
                "/auth/account/password",
                Some("https://app.plbls.fr"),
            ),
        )
        .await;
        assert_eq!(r.statut, StatusCode::OK, "{}", r.corps);

        let r = appeler(&state, requete("GET", "/auth/account", None)).await;
        assert_eq!(r.entete("cache-control"), "no-store");
        assert_eq!(
            serde_json::from_str::<Value>(&r.corps).unwrap(),
            json!({ "email": "alice@example.org", "email_editable": false, "password_length": { "min": 8, "max": 128 }, "otp": false, "recent_login": false, "recovery_codes": null, "passkeys": null })
        );
        let anonyme = Request::get("/auth/account").body(Body::empty()).unwrap();
        assert_eq!(
            appeler(&state, anonyme).await.statut,
            StatusCode::UNAUTHORIZED
        );
    }

    #[tokio::test]
    async fn email_change_seulement_avec_le_code_recu() {
        let _seul = SEUL.lock().await;
        let Some((mut state, kc)) = etat().await else {
            return;
        };
        vider(&state).await;
        let demande = |email: &str| json!({ "current_password": "ancien-mdp", "email": email });
        let (s, v) = envoyer(&state, &kc, "/auth/account/email", demande("b@example.org")).await;
        assert_eq!((s, v["error"].as_str()), (503, Some("email_disabled")));

        let (courriel, mut recus) = boite_mail().await;
        state.courriel = Some(courriel);
        let confirmer = async |code: &str| {
            envoyer(
                &state,
                &kc,
                "/auth/account/email/confirm",
                json!({ "code": code }),
            )
            .await
        };
        let code_de = |mail: &str| {
            let sujet = mail.split("Subject: ").nth(1).unwrap();
            sujet[..6].to_string()
        };
        assert_eq!(confirmer("000000").await.0, 410);
        for (email, erreur) in [
            ("pas une adresse", "email_invalid"),
            ("Alice@example.org", "email_unchanged"),
        ] {
            let (s, v) = envoyer(&state, &kc, "/auth/account/email", demande(email)).await;
            assert_eq!((s, v["error"].as_str()), (400, Some(erreur)));
        }
        let mut faux = demande("b@example.org");
        faux["current_password"] = "faux".into();
        assert_eq!(
            envoyer(&state, &kc, "/auth/account/email", faux).await.0,
            403
        );
        assert!(
            recus.try_recv().is_err(),
            "aucun envoi sans le mot de passe"
        );

        assert_eq!(
            envoyer(&state, &kc, "/auth/account/email", demande("B@example.org"))
                .await
                .0,
            204
        );
        let mail = recus.recv().await.unwrap();
        assert!(mail.contains("RCPT TO:<b@example.org>"), "{mail}");
        let code = code_de(&mail);
        assert_eq!(kc.compte().email, "alice@example.org");
        let mauvais = if code == "000000" { "111111" } else { "000000" };
        assert_eq!(confirmer(mauvais).await.0, 400);
        let (s, v) = confirmer(&code).await;
        assert_eq!((s, v), (200, json!({ "email": "b@example.org" })));
        assert_eq!(kc.compte().email, "b@example.org");
        assert_eq!(confirmer(&code).await.0, 410, "code à usage unique");

        envoyer(
            &state,
            &kc,
            "/auth/account/email",
            demande("prise@example.org"),
        )
        .await;
        let code = code_de(&recus.recv().await.unwrap());
        let (s, v) = confirmer(&code).await;
        assert_eq!((s, v["error"].as_str()), (409, Some("email_taken")));

        envoyer(&state, &kc, "/auth/account/email", demande("c@example.org")).await;
        let code = code_de(&recus.recv().await.unwrap());
        let mauvais = if code == "000000" { "111111" } else { "000000" };
        for _ in 0..5 {
            assert_eq!(confirmer(mauvais).await.0, 400);
        }
        assert_eq!(confirmer(&code).await.0, 429, "le bon code vient trop tard");
        assert_eq!(kc.compte().email, "b@example.org");
    }
}
