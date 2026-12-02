use std::{collections::BTreeMap, fmt::Write};

use axum::{
    extract::State,
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use subtle::ConstantTimeEq;

use super::{InstantHote, InstantService};
use crate::{etat::AppState, http::erreur};

pub const TYPE_CONTENU: &str = "text/plain; version=0.0.4; charset=utf-8";

fn echapper(v: &str) -> String {
    v.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

struct Texte(String);

impl Texte {
    fn famille(
        &mut self,
        nom: &str,
        genre: &str,
        aide: &str,
        valeurs: &[(Vec<(&str, &str)>, f64)],
    ) {
        if valeurs.is_empty() {
            return;
        }
        let _ = writeln!(self.0, "# HELP {nom} {aide}\n# TYPE {nom} {genre}");
        for (labels, v) in valeurs {
            let labels = labels
                .iter()
                .map(|(k, v)| format!("{k}=\"{}\"", echapper(v)))
                .collect::<Vec<_>>()
                .join(",");
            if labels.is_empty() {
                let _ = writeln!(self.0, "{nom} {v}");
            } else {
                let _ = writeln!(self.0, "{nom}{{{labels}}} {v}");
            }
        }
    }

    fn simple(&mut self, nom: &str, genre: &str, aide: &str, v: Option<f64>) {
        let valeurs: Vec<_> = v.into_iter().map(|v| (vec![], v)).collect();
        self.famille(nom, genre, aide, &valeurs);
    }
}

pub fn rendre(hote: Option<&InstantHote>, services: &BTreeMap<String, InstantService>) -> String {
    let mut t = Texte(String::new());
    if let Some(h) = hote {
        t.simple(
            "quai_metrics_sample_timestamp_seconds",
            "gauge",
            "Date du dernier échantillon de l'hôte",
            Some(h.le.timestamp() as f64),
        );
        t.simple(
            "quai_host_cpu_percent",
            "gauge",
            "CPU de l'hôte utilisé, en pour cent",
            h.cpu,
        );
        t.simple(
            "quai_host_cpus",
            "gauge",
            "Coeurs de l'hôte",
            Some(f64::from(h.coeurs)),
        );
        t.simple(
            "quai_host_load1",
            "gauge",
            "Charge moyenne sur 1 minute",
            Some(h.charge[0]),
        );
        t.simple(
            "quai_host_load5",
            "gauge",
            "Charge moyenne sur 5 minutes",
            Some(h.charge[1]),
        );
        t.simple(
            "quai_host_load15",
            "gauge",
            "Charge moyenne sur 15 minutes",
            Some(h.charge[2]),
        );
        t.simple(
            "quai_host_memory_total_bytes",
            "gauge",
            "Mémoire de l'hôte",
            Some(h.memoire.total as f64),
        );
        t.simple(
            "quai_host_memory_used_bytes",
            "gauge",
            "Mémoire utilisée (totale moins disponible)",
            Some(h.memoire.utilise as f64),
        );
        t.simple(
            "quai_host_swap_total_bytes",
            "gauge",
            "Swap de l'hôte",
            Some(h.swap.total as f64),
        );
        t.simple(
            "quai_host_swap_used_bytes",
            "gauge",
            "Swap utilisé",
            Some(h.swap.utilise as f64),
        );
        let disques = |f: fn(&super::OccupationDisque) -> u64| {
            h.disques
                .iter()
                .map(|d| (vec![("mount", d.point.as_str())], f(d) as f64))
                .collect::<Vec<_>>()
        };
        t.famille(
            "quai_host_disk_total_bytes",
            "gauge",
            "Taille du système de fichiers",
            &disques(|d| d.total),
        );
        t.famille(
            "quai_host_disk_used_bytes",
            "gauge",
            "Espace utilisé",
            &disques(|d| d.utilise),
        );
        t.famille(
            "quai_host_disk_available_bytes",
            "gauge",
            "Espace disponible pour un utilisateur ordinaire",
            &disques(|d| d.disponible),
        );
        t.simple(
            "quai_host_network_receive_bytes_total",
            "counter",
            "Octets reçus par les interfaces de l'hôte (hors lo et interfaces de Docker)",
            Some(h.reseau.rx as f64),
        );
        t.simple(
            "quai_host_network_transmit_bytes_total",
            "counter",
            "Octets émis par les interfaces de l'hôte (hors lo et interfaces de Docker)",
            Some(h.reseau.tx as f64),
        );
    }
    let par_service = |f: &dyn Fn(&InstantService) -> Option<f64>| {
        services
            .iter()
            .filter_map(|(n, s)| Some((vec![("service", n.as_str())], f(s)?)))
            .collect::<Vec<_>>()
    };
    let actifs = |f: fn(&InstantService) -> Option<f64>| {
        par_service(&move |s| if s.en_cours > 0 { f(s) } else { None })
    };
    t.famille(
        "quai_service_up",
        "gauge",
        "1 si au moins un conteneur du service tourne",
        &par_service(&|s| Some(f64::from(u8::from(s.en_cours > 0)))),
    );
    t.famille(
        "quai_service_containers_running",
        "gauge",
        "Conteneurs du service qui tournent",
        &par_service(&|s| Some(s.en_cours as f64)),
    );
    t.famille(
        "quai_service_restart_count",
        "gauge",
        "Redémarrages par Docker des conteneurs du service depuis leur création",
        &par_service(&|s| Some(s.redemarrages as f64)),
    );
    t.famille(
        "quai_service_cpu_percent",
        "gauge",
        "CPU du service, en pour cent d'un coeur",
        &actifs(|s| s.cpu),
    );
    t.famille(
        "quai_service_memory_used_bytes",
        "gauge",
        "Mémoire du service hors cache",
        &actifs(|s| Some(s.memoire as f64)),
    );
    t.famille(
        "quai_service_memory_limit_bytes",
        "gauge",
        "Limite mémoire des conteneurs du service",
        &actifs(|s| Some(s.limite as f64)),
    );
    t.famille(
        "quai_service_network_receive_bytes_total",
        "counter",
        "Octets reçus par les conteneurs du service",
        &actifs(|s| Some(s.reseau.rx as f64)),
    );
    t.famille(
        "quai_service_network_transmit_bytes_total",
        "counter",
        "Octets émis par les conteneurs du service",
        &actifs(|s| Some(s.reseau.tx as f64)),
    );
    t.famille(
        "quai_service_block_read_bytes_total",
        "counter",
        "Octets lus sur disque par les conteneurs du service",
        &actifs(|s| Some(s.bloc.lecture as f64)),
    );
    t.famille(
        "quai_service_block_write_bytes_total",
        "counter",
        "Octets écrits sur disque par les conteneurs du service",
        &actifs(|s| Some(s.bloc.ecriture as f64)),
    );
    t.0
}

pub fn autorise(entetes: &HeaderMap, jeton: &str) -> bool {
    entetes
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .is_some_and(|donne| bool::from(donne.as_bytes().ct_eq(jeton.as_bytes())))
}

pub async fn exposer(State(state): State<AppState>, entetes: HeaderMap) -> Response {
    let Some(jeton) = &state.config().prometheus else {
        return crate::http::introuvable();
    };
    if !autorise(&entetes, jeton) {
        let mut r = erreur(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "jeton Prometheus requis",
        );
        r.headers_mut()
            .insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
        return r;
    }
    let s = state.surveillance();
    let mut r = rendre(s.hote().as_ref(), &s.services()).into_response();
    r.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(TYPE_CONTENU));
    r.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}
