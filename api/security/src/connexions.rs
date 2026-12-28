use std::time::Duration;

use crate::{AppState, oidc::KcEvenement, session};

const PERIODE: Duration = Duration::from_secs(30);
const RECUL_MS: i64 = 5_000;
const PAGE: usize = 200;
const PAGES_MAX: usize = 10;

pub async fn suivre(state: AppState) {
    let mut t = tokio::time::interval(PERIODE);
    let mut en_panne = false;
    loop {
        t.tick().await;
        match relever(&state, session::now() as i64 * 1000 - RECUL_MS).await {
            Ok(l) => {
                l.iter().for_each(ecrire);
                en_panne = false;
            }
            Err(e) if !en_panne => {
                tracing::warn!(
                    "connexions non suivies, le compte de service a-t-il realm-management:view-events ? {e:#}"
                );
                en_panne = true;
            }
            Err(_) => {}
        }
    }
}

async fn relever(state: &AppState, jusqu_a: i64) -> anyhow::Result<Vec<KcEvenement>> {
    let Some(depuis) = state.store.dernier_evenement().await? else {
        state.store.noter_evenement(jusqu_a).await?;
        return Ok(Vec::new());
    };
    let mut nouveaux: Vec<KcEvenement> = Vec::new();
    for page in 0..PAGES_MAX {
        let l = state.oidc.evenements(page * PAGE, PAGE).await?;
        let fini = l.len() < PAGE || l.iter().any(|e| e.time <= depuis);
        nouveaux.extend(
            l.into_iter()
                .filter(|e| e.time > depuis && e.time <= jusqu_a),
        );
        if fini {
            break;
        }
    }
    state.store.noter_evenement(jusqu_a.max(depuis)).await?;
    nouveaux.sort_by_key(|e| e.time);
    for e in nouveaux.iter_mut().filter(|e| verifie_ici(e)) {
        e.ip_address = None;
    }
    Ok(nouveaux)
}

fn verifie_ici(e: &KcEvenement) -> bool {
    e.details["grant_type"] == "password" && e.details["client_auth_method"] == "client-secret"
}

fn libelle(e: &KcEvenement) -> &'static str {
    match e.genre.as_str() {
        "LOGIN" if verifie_ici(e) => "mot de passe vérifié avant un changement",
        "LOGIN_ERROR" if verifie_ici(e) => "mot de passe faux avant un changement",
        "LOGIN" => "connexion réussie",
        "LOGIN_ERROR" => "connexion ratée",
        "REGISTER" => "inscription",
        "UPDATE_PASSWORD" | "RESET_PASSWORD" => "mot de passe changé",
        "UPDATE_EMAIL" => "e-mail changé",
        "UPDATE_TOTP" => "double authentification ajoutée",
        "REMOVE_TOTP" => "double authentification retirée",
        "UPDATE_CREDENTIAL" => "moyen de connexion ajouté ou changé",
        "REMOVE_CREDENTIAL" => "moyen de connexion retiré",
        _ => "compte bloqué après trop d'échecs",
    }
}

fn ecrire(e: &KcEvenement) {
    let le = e.time;
    macro_rules! ligne {
        ($niveau:ident) => {
            tracing::$niveau!(
                target: commun::journal::CONNEXION,
                genre = e.genre,
                user = e.user_id,
                ip = e.ip_address,
                client = e.client_id,
                erreur = e.error,
                le,
                "{}",
                libelle(e)
            )
        };
    }
    if matches!(e.genre.as_str(), "LOGIN" | "REGISTER") {
        ligne!(info);
    } else {
        ligne!(warn);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::etat;

    #[tokio::test]
    async fn chaque_evenement_est_releve_une_fois() {
        let Some((state, _kc)) = etat().await else {
            return;
        };
        state.store.noter_evenement(1_000).await.unwrap();
        let temps = |l: Vec<KcEvenement>| l.iter().map(|e| e.time).collect::<Vec<_>>();
        let l = relever(&state, 2_500).await.unwrap();
        assert_eq!(l[0].ip_address, None, "l'adresse serait celle du gateway");
        assert_eq!(libelle(&l[0]), "mot de passe faux avant un changement");
        assert_eq!(l[1].ip_address.as_deref(), Some("1.2.3.4"));
        assert_eq!(temps(l), [1_500, 2_000]);
        assert_eq!(temps(relever(&state, 2_500).await.unwrap()), [0i64; 0]);
        assert_eq!(temps(relever(&state, 9_000).await.unwrap()), [3_000]);
    }
}
