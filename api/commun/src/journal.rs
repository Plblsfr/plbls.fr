use std::{
    fmt,
    time::{Duration, Instant},
};

use axum::{
    extract::{MatchedPath, Request},
    http::{HeaderMap, StatusCode, header},
    middleware::Next,
    response::Response,
};
use serde_json::{Map, Value};
use tracing::{
    Event, Instrument, Subscriber,
    field::{Empty, Field, Visit},
};
use tracing_subscriber::{
    EnvFilter,
    fmt::{
        FmtContext, FormatEvent, FormattedFields,
        format::{JsonFields, Writer},
        time::{FormatTime, SystemTime},
    },
    registry::LookupSpan,
};
use uuid::Uuid;

const CIBLE: &str = "requete";
const MASQUE: &str = "**MASKED**";
const TEXTE_MAX: usize = 300;

pub fn initialiser(source: &'static str) {
    tracing_subscriber::fmt()
        .fmt_fields(JsonFields::new())
        .event_format(FormatJson { source })
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();
    std::panic::set_hook(Box::new(|p| tracing::error!(target: "panique", "{p}")));
}

pub struct FormatJson {
    pub source: &'static str,
}

#[derive(Default)]
struct Champs(Map<String, Value>);

impl Champs {
    fn inserer(&mut self, nom: &str, valeur: &str) {
        if nom == "donnees"
            && let Ok(Value::Object(m)) = serde_json::from_str::<Value>(valeur)
        {
            self.0.extend(m);
            return;
        }
        self.0.insert(nom.into(), valeur.into());
    }
}

impl Visit for Champs {
    fn record_str(&mut self, champ: &Field, valeur: &str) {
        self.inserer(champ.name(), valeur);
    }

    fn record_i64(&mut self, champ: &Field, valeur: i64) {
        self.0.insert(champ.name().into(), valeur.into());
    }

    fn record_u64(&mut self, champ: &Field, valeur: u64) {
        self.0.insert(champ.name().into(), valeur.into());
    }

    fn record_f64(&mut self, champ: &Field, valeur: f64) {
        self.0.insert(champ.name().into(), valeur.into());
    }

    fn record_bool(&mut self, champ: &Field, valeur: bool) {
        self.0.insert(champ.name().into(), valeur.into());
    }

    fn record_debug(&mut self, champ: &Field, valeur: &dyn fmt::Debug) {
        self.inserer(champ.name(), &format!("{valeur:?}"));
    }
}

impl<S> FormatEvent<S, JsonFields> for FormatJson
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    fn format_event(
        &self,
        ctx: &FmtContext<'_, S, JsonFields>,
        mut ecrivain: Writer<'_>,
        evenement: &Event<'_>,
    ) -> fmt::Result {
        let mut horodatage = String::new();
        SystemTime.format_time(&mut Writer::new(&mut horodatage))?;
        let mut sortie = Map::new();
        for span in ctx.event_scope().into_iter().flat_map(|s| s.from_root()) {
            if let Some(f) = span.extensions().get::<FormattedFields<JsonFields>>()
                && let Ok(Value::Object(m)) = serde_json::from_str(&f.fields)
            {
                sortie.extend(m);
            }
        }
        let mut champs = Champs::default();
        evenement.record(&mut champs);
        sortie.extend(champs.0);
        let meta = evenement.metadata();
        sortie.insert("timestamp".into(), horodatage.into());
        sortie.insert("level".into(), meta.level().as_str().into());
        sortie.insert("target".into(), meta.target().into());
        sortie.insert("source".into(), self.source.into());
        writeln!(ecrivain, "{}", Value::Object(sortie))
    }
}

pub fn personne(id: &str) {
    tracing::Span::current().record("user", id);
}

fn entete(h: &HeaderMap, nom: &str) -> Option<String> {
    let v = h.get_all(nom).iter().next_back()?;
    let v: String = String::from_utf8_lossy(v.as_bytes())
        .chars()
        .take(TEXTE_MAX)
        .collect();
    (!v.is_empty()).then_some(v)
}

fn ip(h: &HeaderMap) -> Option<String> {
    entete(h, "cf-connecting-ip").or_else(|| {
        entete(h, "x-forwarded-for")
            .and_then(|v| v.rsplit(',').next().map(|v| v.trim().to_string()))
    })
}

fn chemin(brut: &str, motif: Option<&str>) -> String {
    let secrets: Vec<bool> = motif
        .into_iter()
        .flat_map(|m| m.split('/'))
        .map(|m| matches!(m, "{jeton}" | "{code}" | "{tuile}"))
        .collect();
    let masque: Vec<&str> = brut
        .split('/')
        .enumerate()
        .map(|(i, s)| {
            let long = s.len() >= 32 && Uuid::try_parse(s).is_err();
            if long || secrets.get(i).copied().unwrap_or_default() {
                MASQUE
            } else {
                s
            }
        })
        .collect();
    masque.join("/").chars().take(TEXTE_MAX).collect()
}

fn sonde(chemin: &str) -> bool {
    matches!(chemin, "/healthz" | "/readyz" | "/health" | "/metrics")
}

fn millisecondes(d: Duration) -> f64 {
    (d.as_secs_f64() * 100_000.0).round() / 100.0
}

pub async fn requetes(req: Request, next: Next) -> Response {
    let debut = Instant::now();
    let h = req.headers();
    let motif = req.extensions().get::<MatchedPath>().map(|m| m.as_str());
    let brut = req.uri().path();
    let ignorer = sonde(brut);
    let span = tracing::error_span!(
        target: "requete",
        "requete",
        request_id = %Uuid::new_v4(),
        method = %req.method(),
        path = chemin(brut, motif),
        route = motif,
        ip = ip(h),
        agent = entete(h, header::USER_AGENT.as_str()),
        user = Empty,
    );
    let reponse = next.run(req).instrument(span.clone()).await;
    let statut = reponse.status();
    if ignorer && statut.is_success() {
        return reponse;
    }
    let (status, duration_ms) = (statut.as_u16(), millisecondes(debut.elapsed()));
    span.in_scope(|| match statut {
        s if s.is_server_error() => {
            tracing::error!(target: CIBLE, status, duration_ms, "requête en échec")
        }
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
            tracing::warn!(target: CIBLE, status, duration_ms, "requête refusée")
        }
        _ => tracing::info!(target: CIBLE, status, duration_ms, "requête"),
    });
    reponse
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use axum::{Router, body::Body, routing::get};
    use tower::ServiceExt;
    use tracing::instrument::WithSubscriber;
    use tracing_subscriber::fmt::MakeWriter;

    use super::*;

    #[derive(Clone, Default)]
    struct Tampon(Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for Tampon {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl<'a> MakeWriter<'a> for Tampon {
        type Writer = Tampon;

        fn make_writer(&'a self) -> Self::Writer {
            self.clone()
        }
    }

    impl Tampon {
        fn abonne(&self) -> impl Subscriber + Send + Sync + use<> {
            tracing_subscriber::fmt()
                .fmt_fields(JsonFields::new())
                .event_format(FormatJson { source: "essai" })
                .with_writer(self.clone())
                .finish()
        }

        fn lignes(&self) -> Vec<Value> {
            String::from_utf8(self.0.lock().unwrap().clone())
                .unwrap()
                .lines()
                .map(|l| serde_json::from_str(l).unwrap())
                .collect()
        }
    }

    async fn demander(chemin: &str) -> Vec<Value> {
        let app = Router::new()
            .route("/healthz", get(|| async {}))
            .route(
                "/notes/{id}",
                get(|| async {
                    personne("u1");
                    tracing::warn!(essai = 1.5, "dans la requête");
                }),
            )
            .route("/stream/{jeton}/direct", get(|| async {}))
            .route("/panne", get(|| async { StatusCode::BAD_GATEWAY }))
            .route("/interdit", get(|| async { StatusCode::FORBIDDEN }))
            .layer(axum::middleware::from_fn(requetes));
        let tampon = Tampon::default();
        let req = Request::get(chemin)
            .header("cookie", "secret-du-cookie")
            .header("user-agent", "Essai/1")
            .header("x-forwarded-for", "10.0.0.1, 10.0.0.2")
            .body(Body::empty())
            .unwrap();
        app.oneshot(req)
            .with_subscriber(tampon.abonne())
            .await
            .unwrap();
        tampon.lignes()
    }

    #[tokio::test]
    async fn une_requete_et_ses_messages_partagent_leur_contexte() {
        let l = demander("/notes/42?lat=48.85&lon=2.35").await;
        assert_eq!(l.len(), 2);
        assert_eq!(l[0]["message"], "dans la requête");
        assert_eq!(l[0]["essai"], 1.5);
        assert_eq!(l[0]["request_id"], l[1]["request_id"]);
        for ligne in &l {
            assert_eq!(ligne["user"], "u1");
            assert_eq!(ligne["source"], "essai");
            assert_eq!(ligne["path"], "/notes/42");
            assert_eq!(ligne["route"], "/notes/{id}");
        }
        assert_eq!(l[1]["status"], 200);
        assert_eq!(l[1]["level"], "INFO");
        assert_eq!(l[1]["method"], "GET");
        assert_eq!(l[1]["ip"], "10.0.0.2");
        assert_eq!(l[1]["agent"], "Essai/1");
        assert!(l[1]["duration_ms"].is_f64());
        let texte = format!("{l:?}");
        assert!(!texte.contains("48.85") && !texte.contains("secret-du-cookie"));
    }

    #[tokio::test]
    async fn niveaux_sondes_et_chemin_inconnu() {
        assert!(demander("/healthz").await.is_empty());
        assert_eq!(demander("/panne").await[0]["level"], "ERROR");
        assert_eq!(demander("/interdit").await[0]["level"], "WARN");
        let l = demander("/.env").await;
        assert_eq!(
            (&l[0]["status"], &l[0]["path"]),
            (&404.into(), &"/.env".into())
        );
    }

    #[tokio::test]
    async fn les_jetons_du_chemin_sont_masques() {
        assert_eq!(
            demander("/stream/court/direct").await[0]["path"],
            "/stream/**MASKED**/direct"
        );
        let long = "a".repeat(40);
        assert_eq!(chemin(&format!("/x/{long}"), None), "/x/**MASKED**");
        let uuid = "/x/6f1d3c52-8a4b-4e0f-9c11-2f7a5d1b9e00";
        assert_eq!(chemin(uuid, None), uuid);
    }

    #[test]
    fn donnees_a_plat() {
        let tampon = Tampon::default();
        tracing::subscriber::with_default(tampon.abonne(), || {
            tracing::warn!(donnees = %r#"{"response_status":401}"#, "échange");
        });
        assert_eq!(tampon.lignes()[0]["response_status"], 401);
    }
}
