use std::collections::BTreeSet;

use axum::{
    Json,
    extract::{Path, Query, State},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::Row;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
    AppState, acces, annuaire,
    auth::Caller,
    cache::Portee,
    error::{ApiError, ApiResult, ErrorBody},
    journal,
    moteur::Effectifs,
    settings::Ressources,
    stockage,
};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(manifeste))
        .routes(routes!(effectifs))
        .routes(routes!(verifier))
        .routes(routes!(verifier_comptes))
        .routes(routes!(comptes))
        .routes(routes!(chercher))
        .routes(routes!(administrateurs))
        .routes(routes!(administre))
        .routes(routes!(inviter))
        .routes(routes!(mes_droits))
        .merge(super::admin::demandes::router_service())
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TypeRessource {
    pub key: String,
    pub name: String,
    #[serde(default)]
    pub list_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PermissionDeclaree {
    pub key: String,
    #[serde(default)]
    pub category: String,
    pub label: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub resource_type: Option<String>,
    #[serde(default)]
    pub open_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Manifeste {
    pub app: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub resource_types: Vec<TypeRessource>,
    pub permissions: Vec<PermissionDeclaree>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct ResultatManifeste {
    pub changed: bool,
    pub added: Vec<String>,
    pub obsolete: Vec<String>,
    pub opened_to_everyone: Vec<String>,
}

fn cle_valide(k: &str, max: usize, points: bool) -> bool {
    let mut c = k.chars();
    c.next().is_some_and(|p| p.is_ascii_lowercase())
        && k.len() <= max
        && k.chars().all(|x| {
            x.is_ascii_lowercase()
                || x.is_ascii_digit()
                || x == '-'
                || (points && (x == '.' || x == '_'))
        })
}

fn valider(m: &Manifeste, ressources: &Ressources) -> Result<(), ApiError> {
    if !cle_valide(&m.app, 40, false) {
        return Err(ApiError::BadRequest("clé d'application invalide".into()));
    }
    let types: BTreeSet<&str> = m.resource_types.iter().map(|t| t.key.as_str()).collect();
    if types.len() != m.resource_types.len() {
        return Err(ApiError::BadRequest("type de ressource en double".into()));
    }
    for t in &m.resource_types {
        if !cle_valide(&t.key, 40, true) || t.name.trim().is_empty() {
            return Err(ApiError::BadRequest(format!(
                "type de ressource invalide : {}",
                t.key
            )));
        }
        if !t.list_url.is_empty() && !ressources.hote_autorise(&t.list_url) {
            return Err(ApiError::BadRequest(format!(
                "list_url du type {} refusée : hôte absent de AEGIS__RESSOURCES__ALLOWED_HOSTS",
                t.key
            )));
        }
    }
    let mut vues = BTreeSet::new();
    for p in &m.permissions {
        if !cle_valide(&p.key, 60, true) || p.label.trim().is_empty() {
            return Err(ApiError::BadRequest(format!(
                "permission invalide : {}",
                p.key
            )));
        }
        if !vues.insert(p.key.as_str()) {
            return Err(ApiError::BadRequest(format!(
                "permission en double : {}",
                p.key
            )));
        }
        if let Some(t) = &p.resource_type
            && !types.contains(t.as_str())
        {
            return Err(ApiError::BadRequest(format!(
                "type de ressource non déclaré : {t}"
            )));
        }
    }
    Ok(())
}

#[utoipa::path(put, path = "/v1/manifest", tag = "service", request_body = Manifeste,
    summary = "Déclare les permissions de l'application du jeton",
    description = "Appelé par chaque application à son démarrage puis régulièrement. Idempotent : un manifeste inchangé n'écrit rien. \
Une permission absente devient obsolète (ses règles sont gardées mais ignorées). À la première apparition d'une permission \
`open_default`, une règle `allow *` est ajoutée au rôle « Tout le monde ». Un `list_url` dont l'hôte n'est pas dans \
`AEGIS__RESSOURCES__ALLOWED_HOSTS` (vide = aucun) est refusé. Les permissions `admin` et `admin.*` sont ignorées, sauf pour Entracte : \
l'administration passe par Tanière.",
    security(("serviceToken" = [])),
    responses((status = 200, body = ResultatManifeste), (status = 400, body = ErrorBody), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)))]
async fn manifeste(
    State(state): State<AppState>,
    caller: Caller,
    Json(mut m): Json<Manifeste>,
) -> ApiResult<Json<ResultatManifeste>> {
    let service = caller.service()?;
    if service != m.app || m.app == "aegis" {
        return Err(ApiError::Forbidden);
    }
    valider(&m, &state.settings.ressources)?;
    if m.app != "entracte" {
        m.permissions
            .retain(|p| p.key != "admin" && !p.key.starts_with("admin."));
    }
    if m.permissions.is_empty() {
        return Ok(Json(ResultatManifeste {
            changed: false,
            added: vec![],
            obsolete: vec![],
            opened_to_everyone: vec![],
        }));
    }
    let canon = serde_json::to_vec(&m).map_err(|e| ApiError::Internal(e.to_string()))?;
    let sha: String = Sha256::digest(&canon)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let mut tx = state.db.begin().await?;
    let ancien: Option<String> =
        sqlx::query_scalar("SELECT manifest_sha FROM apps WHERE key = $1 FOR UPDATE")
            .bind(&m.app)
            .fetch_optional(&mut *tx)
            .await?;
    if ancien.as_deref() == Some(sha.as_str()) {
        sqlx::query("UPDATE apps SET seen_at = now() WHERE key = $1")
            .bind(&m.app)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        return Ok(Json(ResultatManifeste {
            changed: false,
            added: vec![],
            obsolete: vec![],
            opened_to_everyone: vec![],
        }));
    }
    sqlx::query(
        "INSERT INTO apps (key, name, description, manifest, manifest_sha, seen_at) VALUES ($1, $2, $3, $4, $5, now())
         ON CONFLICT (key) DO UPDATE SET name = EXCLUDED.name, description = EXCLUDED.description,
             manifest = EXCLUDED.manifest, manifest_sha = EXCLUDED.manifest_sha, seen_at = now()",
    )
    .bind(&m.app)
    .bind(&m.name)
    .bind(&m.description)
    .bind(serde_json::to_value(&m).unwrap_or_default())
    .bind(&sha)
    .execute(&mut *tx)
    .await?;
    for t in &m.resource_types {
        sqlx::query(
            "INSERT INTO resource_types (app, key, name, list_url) VALUES ($1, $2, $3, $4)
             ON CONFLICT (app, key) DO UPDATE SET name = EXCLUDED.name, list_url = EXCLUDED.list_url",
        )
        .bind(&m.app)
        .bind(&t.key)
        .bind(&t.name)
        .bind(&t.list_url)
        .execute(&mut *tx)
        .await?;
    }
    let (mut added, mut ouvertes) = (vec![], vec![]);
    for (i, p) in m.permissions.iter().enumerate() {
        let nom = format!("{}:{}", m.app, p.key);
        let ligne = sqlx::query(
            "INSERT INTO permissions (name, app, key, category, label, description, resource_type, open_default, position)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
             ON CONFLICT (name) DO UPDATE SET category = EXCLUDED.category, label = EXCLUDED.label,
                 description = EXCLUDED.description, resource_type = EXCLUDED.resource_type,
                 open_default = EXCLUDED.open_default, position = EXCLUDED.position, obsolete_at = NULL
             RETURNING (xmax = 0) AS nouvelle",
        )
        .bind(&nom)
        .bind(&m.app)
        .bind(&p.key)
        .bind(&p.category)
        .bind(&p.label)
        .bind(&p.description)
        .bind(&p.resource_type)
        .bind(p.open_default)
        .bind(i as i32)
        .fetch_one(&mut *tx)
        .await?;
        if ligne.try_get::<bool, _>("nouvelle")? {
            added.push(nom.clone());
            if p.open_default {
                sqlx::query(
                    "INSERT INTO rules (subject_kind, subject_id, permission, resource, effect, granted_by)
                     SELECT 'role', id::text, $1, '*', 'allow', $2 FROM roles WHERE system = 'tout-le-monde'
                     ON CONFLICT DO NOTHING",
                )
                .bind(&nom)
                .bind(format!("manifeste:{}", m.app))
                .execute(&mut *tx)
                .await?;
                ouvertes.push(nom);
            }
        }
    }
    let cles: Vec<String> = m.permissions.iter().map(|p| p.key.clone()).collect();
    let obsolete: Vec<String> = sqlx::query_scalar(
        "UPDATE permissions SET obsolete_at = now() WHERE app = $1 AND obsolete_at IS NULL AND key <> ALL($2) RETURNING name",
    )
    .bind(&m.app)
    .bind(&cles)
    .fetch_all(&mut *tx)
    .await?;
    let types: Vec<String> = m.resource_types.iter().map(|t| t.key.clone()).collect();
    sqlx::query(
        "DELETE FROM resource_types t WHERE t.app = $1 AND t.key <> ALL($2)
         AND NOT EXISTS (SELECT 1 FROM permissions p WHERE p.app = t.app AND p.resource_type = t.key)",
    )
    .bind(&m.app)
    .bind(&types)
    .execute(&mut *tx)
    .await?;
    journal::ecrire(
        &mut tx,
        &caller.actor(),
        journal::Entree {
            action: "manifest",
            target_kind: "app",
            target_id: &m.app,
            subject: None,
            detail: json!({"added": added, "obsolete": obsolete, "opened_to_everyone": ouvertes}),
        },
    )
    .await?;
    tx.commit().await?;
    state.cache.invalider(Portee::Tout).await;
    Ok(Json(ResultatManifeste {
        changed: true,
        added,
        obsolete,
        opened_to_everyone: ouvertes,
    }))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DemandeEffectifs {
    pub sub: String,
    pub app: Option<String>,
}

#[utoipa::path(post, path = "/v1/effective", tag = "service", request_body = DemandeEffectifs,
    summary = "Droits effectifs d'un compte",
    description = "Forme calculée : pour chaque permission accordée, les ressources autorisées (`*` = toutes) et refusées. \
Le refus l'emporte. `valid_until` borne la durée de mise en cache. Seules les permissions de l'application du jeton \
sont rendues ; `app`, facultatif, ne peut nommer qu'elle (403 sinon). \
L'appel note la dernière activité du compte ; l'e-mail et le nom de l'annuaire ne viennent que de la synchronisation Keycloak.",
    security(("serviceToken" = [])),
    responses((status = 200, body = Effectifs), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)))]
async fn effectifs(
    State(state): State<AppState>,
    caller: Caller,
    Json(d): Json<DemandeEffectifs>,
) -> ApiResult<Json<Effectifs>> {
    let service = caller.service()?;
    if d.sub.trim().is_empty() {
        return Err(ApiError::BadRequest("sub vide".into()));
    }
    if d.app.as_deref().is_some_and(|a| a != service) {
        return Err(ApiError::Forbidden);
    }
    let service = service.to_string();
    let (db, sub) = (state.db.clone(), d.sub.clone());
    tokio::spawn(async move {
        if let Err(e) = annuaire::vu(&db, &sub, None, None).await {
            tracing::warn!("annuaire : {e}");
        }
    });
    let e = stockage::effectifs(&state, &d.sub).await?;
    Ok(Json(e.filtrer(Some(&service))))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DemandeVerification {
    pub sub: String,
    pub permission: String,
    pub resource: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct Verdict {
    pub allowed: bool,
}

#[utoipa::path(post, path = "/v1/check", tag = "service", request_body = DemandeVerification,
    summary = "Le compte a-t-il cette permission (sur cette ressource) ?",
    security(("serviceToken" = [])),
    responses((status = 200, body = Verdict), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)))]
async fn verifier(
    State(state): State<AppState>,
    caller: Caller,
    Json(d): Json<DemandeVerification>,
) -> ApiResult<Json<Verdict>> {
    caller.service()?;
    let e = stockage::effectifs(&state, &d.sub).await?;
    Ok(Json(Verdict {
        allowed: e.autorise(&d.permission, d.resource.as_deref()),
    }))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DemandeVerificationComptes {
    pub subs: Vec<String>,
    pub permission: String,
    pub resource: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct ComptesAutorises {
    pub allowed: Vec<String>,
}

#[utoipa::path(post, path = "/v1/check/batch", tag = "service", request_body = DemandeVerificationComptes,
    summary = "Lesquels de ces comptes ont cette permission (sur cette ressource) ?",
    description = "Même calcul que `POST /v1/check`, pour 1 à 500 `sub` par appel : rend, triés et sans doublon, ceux qui ont la \
permission. N'inscrit aucun compte et ne note pas leur activité.",
    security(("serviceToken" = [])),
    responses((status = 200, body = ComptesAutorises), (status = 400, body = ErrorBody), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)))]
async fn verifier_comptes(
    State(state): State<AppState>,
    caller: Caller,
    Json(d): Json<DemandeVerificationComptes>,
) -> ApiResult<Json<ComptesAutorises>> {
    caller.service()?;
    if d.subs.is_empty() || d.subs.len() > COMPTES_MAX {
        return Err(ApiError::BadRequest(format!(
            "de 1 à {COMPTES_MAX} comptes par appel"
        )));
    }
    let mut allowed = Vec::new();
    for sub in d.subs.into_iter().collect::<BTreeSet<_>>() {
        if sub.trim().is_empty() {
            continue;
        }
        if stockage::effectifs(&state, &sub)
            .await?
            .autorise(&d.permission, d.resource.as_deref())
        {
            allowed.push(sub);
        }
    }
    Ok(Json(ComptesAutorises { allowed }))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DemandeComptes {
    #[serde(default)]
    pub subs: Vec<String>,
    #[serde(default)]
    pub emails: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct CompteConnu {
    pub sub: String,
    pub display_name: Option<String>,
    pub in_keycloak: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct ComptesConnus {
    pub accounts: Vec<CompteConnu>,
}

pub const COMPTES_MAX: usize = 500;

#[utoipa::path(post, path = "/v1/accounts/lookup", tag = "service", request_body = DemandeComptes,
    summary = "Lesquels de ces comptes sont dans l'annuaire ?",
    description = "Lecture seule : ne rend que les comptes connus de l'annuaire, avec leur nom et leur présence dans Keycloak, \
sans e-mail, et n'en inscrit aucun. De 1 à 500 `sub` par appel. Avec `emails` à la place de `subs`, rend les comptes de ces \
adresses exactes, chacun avec l'adresse demandée ; une adresse seule absente de l'annuaire est cherchée dans Keycloak.",
    security(("serviceToken" = [])),
    responses((status = 200, body = ComptesConnus), (status = 400, body = ErrorBody), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)))]
async fn comptes(
    State(state): State<AppState>,
    caller: Caller,
    Json(d): Json<DemandeComptes>,
) -> ApiResult<Json<ComptesConnus>> {
    caller.service()?;
    let par_email = !d.emails.is_empty();
    let n = d.subs.len() + d.emails.len();
    if n == 0 || n > COMPTES_MAX || (par_email && !d.subs.is_empty()) {
        return Err(ApiError::BadRequest(format!(
            "de 1 à {COMPTES_MAX} comptes par appel, par `subs` ou par `emails`"
        )));
    }
    let trouves: Vec<annuaire::Compte> = if par_email {
        annuaire::par_email(&state, &d.emails).await?
    } else {
        annuaire::par_sub(&state.db, &d.subs)
            .await?
            .into_values()
            .collect()
    };
    let mut accounts: Vec<CompteConnu> = trouves
        .into_iter()
        .map(|c| CompteConnu {
            sub: c.sub,
            display_name: c.display_name,
            in_keycloak: c.in_keycloak,
            email: c.email.filter(|_| par_email),
        })
        .collect();
    accounts.sort_by(|a, b| a.sub.cmp(&b.sub));
    Ok(Json(ComptesConnus { accounts }))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DemandeRecherche {
    pub q: String,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct ComptesTrouves {
    pub subs: Vec<String>,
}

#[utoipa::path(post, path = "/v1/accounts/search", tag = "service", request_body = DemandeRecherche,
    summary = "Comptes de l'annuaire dont le nom ou l'adresse contient ce texte",
    description = "Lecture seule : ne rend que des `sub`, jamais l'adresse. Texte de 1 à 100 caractères, 500 comptes au plus.",
    security(("serviceToken" = [])),
    responses((status = 200, body = ComptesTrouves), (status = 400, body = ErrorBody), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)))]
async fn chercher(
    State(state): State<AppState>,
    caller: Caller,
    Json(d): Json<DemandeRecherche>,
) -> ApiResult<Json<ComptesTrouves>> {
    caller.service()?;
    let q = d.q.trim().to_lowercase();
    if q.is_empty() || q.chars().count() > 100 {
        return Err(ApiError::BadRequest("de 1 à 100 caractères".into()));
    }
    let subs = sqlx::query_scalar(
        "SELECT sub FROM accounts WHERE lower(email) LIKE '%' || $1 || '%' OR lower(display_name) LIKE '%' || $1 || '%'
         ORDER BY sub LIMIT 500",
    )
    .bind(commun::sql::echapper_like(&q))
    .fetch_all(&state.db)
    .await?;
    Ok(Json(ComptesTrouves { subs }))
}

#[utoipa::path(get, path = "/v1/administrators", tag = "service",
    summary = "Comptes qui administrent les accès à cet instant (Estompe seulement)",
    description = "Rôle Keycloak d'administration et double authentification, relus à la passerelle, compte par compte (200 au plus). \
Sert à prévenir d'une demande d'accès.",
    security(("serviceToken" = [])),
    responses((status = 200, body = ComptesTrouves), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)))]
async fn administrateurs(
    State(state): State<AppState>,
    caller: Caller,
) -> ApiResult<Json<ComptesTrouves>> {
    caller.service_estompe()?;
    Ok(Json(ComptesTrouves {
        subs: acces::administrateurs(&state).await?,
    }))
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct Administre {
    pub admin: bool,
}

#[utoipa::path(get, path = "/v1/administrators/{sub}", tag = "service", params(("sub" = String, Path)),
    summary = "Ce compte administre-t-il Plbls à cet instant ?",
    description = "Rôle Keycloak d'administration et double authentification, relus à la passerelle. Ouvert à tout service : \
chacun s'en sert pour ouvrir sa propre administration.",
    security(("serviceToken" = [])),
    responses((status = 200, body = Administre), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody), (status = 502, body = ErrorBody)))]
async fn administre(
    State(state): State<AppState>,
    caller: Caller,
    Path(sub): Path<String>,
) -> ApiResult<Json<Administre>> {
    caller.service()?;
    Ok(Json(Administre {
        admin: acces::administre(&state, &sub).await?,
    }))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AccesInvitation {
    pub sub: String,
    pub inviter: String,
    #[serde(default)]
    pub server: String,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct AccesDonne {
    pub granted: bool,
}

#[utoipa::path(post, path = "/v1/invited-access", tag = "service", request_body = AccesInvitation,
    summary = "Ouvre Plbls à une personne invitée par un administrateur (Estompe seulement)",
    description = "`granted: true` si le compte peut entrer après l'appel. Donne au plus les rôles « Messagerie » et « Membre \
complet », jamais un rôle qui contient un droit d'administration, et seulement si `inviter` administre encore les accès à cet \
instant et si aucun administrateur ne s'est jamais occupé de ce compte : un accès retiré ou refusé ne revient pas par un lien. \
Écrit au journal (`access.invite`).",
    security(("serviceToken" = [])),
    responses((status = 200, body = AccesDonne), (status = 400, body = ErrorBody), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody), (status = 502, body = ErrorBody)))]
async fn inviter(
    State(state): State<AppState>,
    caller: Caller,
    Json(d): Json<AccesInvitation>,
) -> ApiResult<Json<AccesDonne>> {
    caller.service_estompe()?;
    if d.sub.trim().is_empty() || d.sub.len() > 200 || d.server.chars().count() > 100 {
        return Err(ApiError::BadRequest("demande invalide".into()));
    }
    if acces::peut_entrer(&state, &d.sub).await? {
        return Ok(Json(AccesDonne { granted: true }));
    }
    if d.sub == d.inviter
        || !acces::jamais_traite(&state.db, &d.sub).await?
        || !acces::administre(&state, &d.inviter).await?
    {
        return Ok(Json(AccesDonne { granted: false }));
    }
    let mut tx = state.db.begin().await?;
    let detail = json!({"inviter": d.inviter, "server": d.server});
    match acces::accorder(&mut tx, &d.sub, &caller.actor(), "access.invite", detail).await {
        Ok(_) => {}
        Err(ApiError::Conflict(m)) => {
            tracing::warn!("invitation sans effet : {m}");
            return Ok(Json(AccesDonne { granted: false }));
        }
        Err(e) => return Err(e),
    }
    tx.commit().await?;
    state.cache.invalider(Portee::Compte(&d.sub)).await;
    Ok(Json(AccesDonne {
        granted: acces::peut_entrer(&state, &d.sub).await?,
    }))
}

#[derive(Deserialize, IntoParams)]
struct FiltreApp {
    app: Option<String>,
}

#[utoipa::path(get, path = "/v1/me/effective", tag = "utilisateur", params(FiltreApp),
    summary = "Droits effectifs du compte connecté",
    security(("gatewayIdentity" = [])),
    responses((status = 200, body = Effectifs), (status = 401, body = ErrorBody), (status = 403, body = ErrorBody)))]
async fn mes_droits(
    State(state): State<AppState>,
    caller: Caller,
    Query(f): Query<FiltreApp>,
) -> ApiResult<Json<Effectifs>> {
    let Caller::User(sub) = &caller else {
        return Err(ApiError::Forbidden);
    };
    let e = stockage::effectifs(&state, sub).await?;
    Ok(Json(e.filtrer(f.app.as_deref())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m() -> Manifeste {
        serde_json::from_value(json!({
            "app": "estompe", "name": "Estompe",
            "resource_types": [{"key": "server", "name": "Serveur"}],
            "permissions": [
                {"key": "gifs.use", "label": "GIF", "open_default": true},
                {"key": "vocal.screen", "label": "Écran", "resource_type": "server"}
            ]
        }))
        .unwrap()
    }

    fn hotes() -> Ressources {
        Ressources {
            allowed_hosts: "estompe-api".into(),
        }
    }

    #[test]
    fn list_url_limitee_aux_hotes_autorises() {
        let mut x = m();
        x.resource_types[0].list_url =
            "http://estompe-api:8080/internal/aegis/resources/server".into();
        assert!(valider(&x, &hotes()).is_ok());
        assert!(
            valider(&x, &Ressources::default()).is_err(),
            "liste vide : refus"
        );
        x.resource_types[0].list_url = "http://169.254.169.254/latest/meta-data".into();
        assert!(valider(&x, &hotes()).is_err());
        x.resource_types[0].list_url = "file:///etc/passwd".into();
        assert!(valider(&x, &hotes()).is_err());
        assert!(
            valider(&m(), &Ressources::default()).is_ok(),
            "sans list_url"
        );
    }

    #[test]
    fn validation_du_manifeste() {
        assert!(valider(&m(), &hotes()).is_ok());
        let mut x = m();
        x.permissions[1].resource_type = Some("inconnu".into());
        assert!(valider(&x, &hotes()).is_err());
        let mut x = m();
        x.permissions.push(x.permissions[0].clone());
        assert!(valider(&x, &hotes()).is_err());
        let mut x = m();
        x.app = "Estompe".into();
        assert!(valider(&x, &hotes()).is_err());
        let mut x = m();
        x.permissions[0].key = "a b".into();
        assert!(valider(&x, &hotes()).is_err());
    }
}
