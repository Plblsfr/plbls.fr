use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::{AppState, annuaire, error::ApiError, journal, stockage};

pub const ENTRER: &str = "estompe:access";
pub const ROLES_HABITUELS: [&str; 2] = ["Messagerie", "Membre complet"];

pub async fn peut_entrer(state: &AppState, sub: &str) -> sqlx::Result<bool> {
    Ok(stockage::effectifs(state, sub)
        .await?
        .autorise(ENTRER, None))
}

pub async fn administre(state: &AppState, sub: &str) -> Result<bool, ApiError> {
    if !annuaire::un(&state.db, sub).await?.in_keycloak {
        return Ok(false);
    }
    Ok(annuaire::administration(state, sub)
        .await?
        .is_some_and(|a| a.role && a.second_facteur))
}

pub async fn administrateurs(state: &AppState) -> Result<Vec<String>, ApiError> {
    let candidats: Vec<String> = sqlx::query_scalar(
        "SELECT a.sub FROM accounts a WHERE a.in_keycloak
         ORDER BY EXISTS (SELECT 1 FROM audit_log l WHERE l.actor = a.sub) DESC, a.sub LIMIT 200",
    )
    .fetch_all(&state.db)
    .await?;
    let mut subs = Vec::new();
    for sub in candidats {
        match administre(state, &sub).await {
            Ok(true) => subs.push(sub),
            Ok(false) => {}
            Err(e) => tracing::warn!("rôles d'un administrateur : {e:?}"),
        }
    }
    Ok(subs)
}

async fn roles_habituels(c: &mut PgConnection) -> Result<Vec<(Uuid, String)>, ApiError> {
    let roles: Vec<(Uuid, String, bool)> = sqlx::query_as(
        "SELECT r.id, r.name, EXISTS (SELECT 1 FROM rules x WHERE x.subject_kind = 'role' AND x.subject_id = r.id::text
                 AND x.permission = $2 AND x.effect = 'allow' AND x.resource = '*' AND (x.expires_at IS NULL OR x.expires_at > now()))
         FROM roles r WHERE r.system IS NULL AND lower(r.name) = ANY($1)
           AND NOT EXISTS (SELECT 1 FROM rules x JOIN permissions p ON p.name = x.permission
                WHERE x.subject_kind = 'role' AND x.subject_id = r.id::text AND x.effect = 'allow'
                  AND (p.key = 'admin' OR p.key LIKE 'admin.%'))
         ORDER BY r.name",
    )
    .bind(ROLES_HABITUELS.map(str::to_lowercase))
    .bind(ENTRER)
    .fetch_all(c)
    .await?;
    if !roles.iter().any(|(_, _, ouvre)| *ouvre) {
        return Err(ApiError::Conflict(
            "Aucun rôle « Messagerie » ou « Membre complet » ne donne l'accès à Plbls : choisis un autre rôle, ou crée-les dans l'onglet Rôles."
                .into(),
        ));
    }
    Ok(roles.into_iter().map(|(id, nom, _)| (id, nom)).collect())
}

pub async fn ouvrir(
    c: &mut PgConnection,
    sub: &str,
    acteur: &str,
) -> Result<Vec<String>, ApiError> {
    match accorder(c, sub, acteur, "access.grant", json!({})).await {
        Err(ApiError::Conflict(_)) => {}
        r => return r,
    }
    sqlx::query(
        "INSERT INTO rules (subject_kind, subject_id, permission, resource, effect, granted_by)
         VALUES ('account', $1, $2, '*', 'allow', $3)
         ON CONFLICT (subject_kind, subject_id, permission, resource)
         DO UPDATE SET effect = 'allow', expires_at = NULL, granted_by = EXCLUDED.granted_by, created_at = now()
         WHERE rules.expires_at <= now()",
    )
    .bind(sub)
    .bind(ENTRER)
    .bind(acteur)
    .execute(&mut *c)
    .await?;
    noter(c, sub, acteur, "access.grant", json!({"roles": []})).await?;
    Ok(vec![])
}

pub async fn accorder(
    c: &mut PgConnection,
    sub: &str,
    acteur: &str,
    action: &str,
    mut detail: Value,
) -> Result<Vec<String>, ApiError> {
    annuaire::assurer(c, sub).await?;
    let mut noms = Vec::new();
    for (id, nom) in roles_habituels(c).await? {
        sqlx::query(
            "INSERT INTO role_bindings (role_id, subject_kind, subject_id, granted_by) VALUES ($1, 'account', $2, $3)
             ON CONFLICT (role_id, subject_kind, subject_id, coalesce(scope_type, ''), coalesce(scope_id, ''))
             DO UPDATE SET expires_at = NULL, granted_by = EXCLUDED.granted_by, created_at = now()
             WHERE role_bindings.expires_at <= now()",
        )
        .bind(id)
        .bind(sub)
        .bind(acteur)
        .execute(&mut *c)
        .await?;
        noms.push(nom);
    }
    detail["roles"] = json!(noms);
    noter(c, sub, acteur, action, detail).await?;
    Ok(noms)
}

async fn noter(
    c: &mut PgConnection,
    sub: &str,
    acteur: &str,
    action: &str,
    detail: Value,
) -> sqlx::Result<()> {
    journal::ecrire(
        c,
        acteur,
        journal::Entree {
            action,
            target_kind: "account",
            target_id: sub,
            subject: Some(sub),
            detail,
        },
    )
    .await
}

pub async fn jamais_traite(db: &PgPool, sub: &str) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT NOT EXISTS (SELECT 1 FROM audit_log WHERE subject = $1 AND action <> 'access.refuse')
            AND NOT EXISTS (SELECT 1 FROM role_bindings WHERE subject_kind = 'account' AND subject_id = $1)
            AND NOT EXISTS (SELECT 1 FROM rules WHERE subject_kind = 'account' AND subject_id = $1)
            AND NOT EXISTS (SELECT 1 FROM group_members WHERE sub = $1)
            AND NOT EXISTS (SELECT 1 FROM access_requests WHERE sub = $1 AND permission = $2 AND refused_at IS NOT NULL)
            AND NOT EXISTS (SELECT 1 FROM accounts WHERE sub = $1 AND (suspended OR NOT in_keycloak))",
    )
    .bind(sub)
    .bind(ENTRER)
    .fetch_one(db)
    .await
}
