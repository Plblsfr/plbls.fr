use std::{sync::Mutex, time::Duration};

use axum::body::Bytes;
use estompe_core::sniff;

use super::*;

pub(super) const APERCU_MAX: usize = 256 * 1024;
pub(super) const APERCU_VIE: Duration = Duration::from_secs(90);

type Cle = (String, String);

#[derive(Clone, Default)]
pub struct Apercus(Arc<Mutex<HashMap<Cle, (Bytes, Instant)>>>);

impl Apercus {
    fn table(&self) -> std::sync::MutexGuard<'_, HashMap<Cle, (Bytes, Instant)>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn deposer(&self, salon: &str, user: &str, image: Bytes, t: Instant) {
        let mut table = self.table();
        table.retain(|_, (_, depose)| t.saturating_duration_since(*depose) < APERCU_VIE);
        table.insert((salon.to_string(), user.to_string()), (image, t));
    }

    pub fn lire(&self, salon: &str, user: &str, t: Instant) -> Option<Bytes> {
        self.table()
            .get(&(salon.to_string(), user.to_string()))
            .filter(|(_, depose)| t.saturating_duration_since(*depose) < APERCU_VIE)
            .map(|(image, _)| image.clone())
    }

    pub fn retirer(&self, salon: &str, user: &str) {
        self.table().remove(&(salon.to_string(), user.to_string()));
    }
}

fn sans_partage() -> Response {
    write_err(
        StatusCode::CONFLICT,
        "not_sharing",
        "vous ne partagez pas votre écran dans ce salon",
    )
}

pub(super) async fn deposer_apercu(
    State(state): State<AppState>,
    ActiveUser(u): ActiveUser,
    Extension(apercus): Extension<Apercus>,
    Path(p): Params,
    body: Body,
) -> Result<Response, Response> {
    let salon = salon_vocal(&state, param(&p, "cid"), &u.id).await?;
    let Ok(image) = to_bytes(body, APERCU_MAX).await else {
        return Ok(write_err(
            StatusCode::PAYLOAD_TOO_LARGE,
            "too_large",
            "aperçu trop lourd (256 Kio au plus)",
        ));
    };
    if sniff::detecter(&image) != "image/jpeg" {
        return Ok(write_err(
            StatusCode::BAD_REQUEST,
            "bad_image",
            "l'aperçu doit être une image JPEG",
        ));
    }
    match Lk::new(&state.config().livekit)
        .participants(&salon.id)
        .await
    {
        Ok(ps) if ps.iter().any(|p| p.user_id == u.id && p.screen) => {}
        Ok(_) | Err(Erreur::Absent) => return Ok(sans_partage()),
        Err(_) => return Ok(injoignable()),
    }
    apercus.deposer(&salon.id, &u.id, image, Instant::now());
    Ok(StatusCode::NO_CONTENT.into_response())
}

pub(super) async fn retirer_apercu(
    State(state): State<AppState>,
    ActiveUser(u): ActiveUser,
    Extension(apercus): Extension<Apercus>,
    Path(p): Params,
) -> Result<Response, Response> {
    let salon = salon_vocal(&state, param(&p, "cid"), &u.id).await?;
    apercus.retirer(&salon.id, &u.id);
    Ok(StatusCode::NO_CONTENT.into_response())
}

pub(super) async fn lire_apercu(
    State(state): State<AppState>,
    ActiveUser(u): ActiveUser,
    Extension(apercus): Extension<Apercus>,
    Path(p): Params,
) -> Result<Response, Response> {
    let salon = salon_vocal(&state, param(&p, "cid"), &u.id).await?;
    let Some(image) = apercus.lire(&salon.id, param(&p, "uid"), Instant::now()) else {
        return Ok(write_err(
            StatusCode::NOT_FOUND,
            "no_preview",
            "aucun aperçu récent de ce partage",
        ));
    };
    Ok((
        [
            (header::CONTENT_TYPE, "image/jpeg"),
            (header::CACHE_CONTROL, "private, no-store"),
        ],
        image,
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apercu_expire_et_purge() {
        let a = Apercus::default();
        let t = Instant::now();
        a.deposer("s", "u", Bytes::from_static(b"1"), t);
        assert_eq!(
            a.lire("s", "u", t + APERCU_VIE / 2).as_deref(),
            Some(&b"1"[..])
        );
        assert_eq!(a.lire("s", "autre", t), None);
        assert_eq!(a.lire("s", "u", t + APERCU_VIE), None);
        a.deposer("s", "v", Bytes::from_static(b"2"), t + APERCU_VIE);
        assert_eq!(a.table().len(), 1);
        a.retirer("s", "v");
        assert!(a.table().is_empty());
    }
}
