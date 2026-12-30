use axum::{extract::State, response::Response};
use serde_json::{Value, json};

use crate::{arr::Service, etat::AppState, http::ok, sante};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Espace {
    pub chemin: String,
    pub libre: i64,
    pub total: i64,
}

pub struct Releve {
    pub service: Service,
    pub espaces: Vec<Espace>,
    pub dossiers: Vec<String>,
    pub titres: Vec<(String, i64)>,
}

#[derive(Debug, PartialEq, Eq)]
struct Disque {
    espace: Espace,
    parts: Vec<(Service, i64)>,
}

fn contient(dossier: &str, chemin: &str) -> bool {
    let d = dossier.trim_end_matches('/');
    chemin
        .strip_prefix(d)
        .is_some_and(|r| r.is_empty() || r.starts_with('/'))
}

fn porteur<'a>(espaces: &'a [Espace], chemin: &str) -> Option<&'a Espace> {
    espaces
        .iter()
        .filter(|e| contient(&e.chemin, chemin))
        .max_by_key(|e| e.chemin.trim_end_matches('/').len())
}

fn meme_disque(a: &Espace, b: &Espace) -> bool {
    a.total == b.total && (a.libre - b.libre).abs() <= a.total / 1000
}

fn regrouper(releves: &[Releve]) -> Vec<Disque> {
    let mut disques: Vec<Disque> = Vec::new();
    for r in releves {
        let vides = r.dossiers.iter().map(|d| (d, 0));
        for (chemin, taille) in vides.chain(r.titres.iter().map(|(c, t)| (c, *t))) {
            let Some(e) = porteur(&r.espaces, chemin) else {
                continue;
            };
            let i = disques
                .iter()
                .position(|d| meme_disque(&d.espace, e))
                .unwrap_or_else(|| {
                    disques.push(Disque {
                        espace: e.clone(),
                        parts: Vec::new(),
                    });
                    disques.len() - 1
                });
            let parts = &mut disques[i].parts;
            match parts.iter_mut().find(|(s, _)| *s == r.service) {
                Some((_, t)) => *t += taille,
                None => parts.push((r.service, taille)),
            }
        }
    }
    disques
}

async fn relever(state: AppState, service: Service) -> Option<Releve> {
    let c = sante::client(&state, service)?;
    let (espaces, dossiers, titres) = tokio::join!(c.espaces(), c.dossiers(), c.occupation());
    let lu = |quoi: &str, e: String| tracing::debug!("{} : {quoi} illisible ({e})", service.nom());
    Some(Releve {
        service,
        espaces: espaces.map_err(|e| lu("place", e)).ok()?,
        dossiers: dossiers
            .map_err(|e| lu("dossiers", e))
            .unwrap_or_default()
            .iter()
            .filter_map(|d| d["path"].as_str().map(String::from))
            .collect(),
        titres: titres.map_err(|e| lu("titres", e)).unwrap_or_default(),
    })
}

pub async fn lister(State(state): State<AppState>) -> Response {
    let (films, series, musique) = tokio::join!(
        relever(state.clone(), Service::Radarr),
        relever(state.clone(), Service::Sonarr),
        relever(state.clone(), Service::Lidarr),
    );
    let releves: Vec<Releve> = [films, series, musique].into_iter().flatten().collect();
    let disques: Vec<Value> = regrouper(&releves)
        .iter()
        .map(|d| {
            json!({
                "path": d.espace.chemin,
                "free": d.espace.libre,
                "total": d.espace.total,
                "parts": d.parts.iter().map(|(s, t)| json!({ "service": s.cle(), "size": t })).collect::<Vec<_>>(),
            })
        })
        .collect();
    ok(&json!({ "disks": disques }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn espace(chemin: &str, libre: i64, total: i64) -> Espace {
        Espace {
            chemin: chemin.into(),
            libre,
            total,
        }
    }

    #[test]
    fn un_disque_vu_par_deux_services_n_est_compte_qu_une_fois() {
        let films = Releve {
            service: Service::Radarr,
            espaces: vec![espace("/", 5, 50), espace("/films", 9000, 40_000)],
            dossiers: vec!["/films".into()],
            titres: vec![("/films/A".into(), 100), ("/films/B".into(), 200)],
        };
        let series = Releve {
            service: Service::Sonarr,
            espaces: vec![espace("/series", 9010, 40_000), espace("/usb", 1, 10)],
            dossiers: vec!["/series".into(), "/usb/tv".into()],
            titres: vec![("/series/C".into(), 50), ("/ailleurs/D".into(), 7)],
        };
        let d = regrouper(&[films, series]);
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].espace.chemin, "/films");
        assert_eq!(d[0].parts, [(Service::Radarr, 300), (Service::Sonarr, 50)]);
        assert_eq!(d[1].espace.chemin, "/usb");
        assert_eq!(d[1].parts, [(Service::Sonarr, 0)]);
    }

    #[test]
    fn dossier_porteur_le_plus_precis() {
        let e = [espace("/", 1, 1), espace("/data", 2, 2)];
        assert_eq!(porteur(&e, "/data/x"), Some(&e[1]));
        assert_eq!(porteur(&e, "/database"), Some(&e[0]));
        assert_eq!(porteur(&e[1..], "/database"), None);
    }
}
