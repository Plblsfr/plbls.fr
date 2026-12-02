use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};

use axum::{Router, extract::Request, http::StatusCode, response::IntoResponse};
use serde_json::{Value, json};
use tokio::{net::TcpListener, task::JoinHandle};

use super::{
    installation::{self, Essai},
    paquet::{self, tests as ex},
};
use crate::{
    proxy::{
        aiguilleur::Drainage,
        controle::{Aiguillage, ErreurProxy, FutProxy},
    },
    testutil::{Env, env_etat},
};

type Contenus = Arc<Mutex<HashMap<String, (u16, Vec<u8>)>>>;

struct Fichiers {
    url: String,
    contenus: Contenus,
    tache: JoinHandle<()>,
}

impl Drop for Fichiers {
    fn drop(&mut self) {
        self.tache.abort();
    }
}

impl Fichiers {
    fn poser(&self, chemin: &str, statut: u16, octets: Vec<u8>) {
        self.contenus
            .lock()
            .unwrap()
            .insert(chemin.into(), (statut, octets));
    }
}

async fn faux_github() -> Fichiers {
    let contenus: Contenus = Arc::default();
    let c = contenus.clone();
    let app = Router::new().fallback(move |req: Request| {
        let c = c.clone();
        async move {
            match c.lock().unwrap().get(req.uri().path()).cloned() {
                Some((s, o)) => (StatusCode::from_u16(s).unwrap(), o).into_response(),
                None => StatusCode::NOT_FOUND.into_response(),
            }
        }
    });
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let tache = tokio::spawn(async move {
        axum::serve(l, app).await.ok();
    });
    let f = Fichiers {
        url,
        contenus,
        tache,
    };
    let archive = paquet::archive(ex::V, ex::CIBLE);
    let fichier = |nom: &str| json!({"name": nom, "browser_download_url": format!("{}/telecharger/{nom}", f.url), "size": 1});
    let releases = json!([
        {"tag_name": "quai-v9.9.9", "body": "Nouveautés de la 9.9.9", "published_at": "2026-12-01T10:00:00Z",
         "html_url": "https://github.com/Plblsfr/plbls.fr/releases/tag/quai-v9.9.9",
         "assets": [fichier("SHA256SUMS"), fichier("SHA256SUMS.minisig"), fichier(&archive)]},
        {"tag_name": "quai-v0.0.1"}
    ]);
    f.poser(
        "/repos/Plblsfr/plbls.fr/releases",
        200,
        releases.to_string().into_bytes(),
    );
    f.poser("/telecharger/SHA256SUMS", 200, ex::SOMMES_SIGNEES.to_vec());
    f.poser(
        "/telecharger/SHA256SUMS.minisig",
        200,
        ex::SIGNATURE.as_bytes().to_vec(),
    );
    f.poser(
        &format!("/telecharger/{archive}"),
        200,
        ex::ARCHIVE.to_vec(),
    );
    f
}

#[derive(Default)]
struct FauxProxy {
    version: Mutex<String>,
    redemarrages: AtomicUsize,
    absent: AtomicBool,
}

impl Aiguillage for FauxProxy {
    fn recharger(&self) -> FutProxy<'_, usize> {
        Box::pin(async { Ok(0) })
    }

    fn drainer(&self, _: std::net::IpAddr, _: Duration) -> FutProxy<'_, Drainage> {
        Box::pin(async {
            Ok(Drainage {
                restantes: 0,
                attendu_ms: 0,
            })
        })
    }

    fn version(&self) -> FutProxy<'_, String> {
        Box::pin(async { Ok(self.version.lock().unwrap().clone()) })
    }

    fn redemarrer(&self) -> FutProxy<'_, ()> {
        Box::pin(async {
            if self.absent.load(Ordering::SeqCst) {
                return Err(ErreurProxy::Injoignable("absent".into()));
            }
            self.redemarrages.fetch_add(1, Ordering::SeqCst);
            Ok(())
        })
    }
}

struct Banc {
    e: Env,
    github: Fichiers,
    dossier: tempfile::TempDir,
    sortie: Arc<AtomicUsize>,
    proxy: Arc<FauxProxy>,
}

impl Banc {
    fn installation(&self) -> PathBuf {
        self.dossier.path().join("opt")
    }

    fn bin(&self) -> PathBuf {
        installation::bin(&self.installation())
    }

    fn lire(&self, nom: &str) -> String {
        std::fs::read_to_string(self.bin().join(nom)).unwrap_or_default()
    }

    async fn historique(&self) -> Value {
        self.e.get("admin", "/update").await.json()["history"][0].clone()
    }

    async fn attendre_fin(&self) -> Value {
        for _ in 0..200 {
            let h = self.historique().await;
            if h["state"] != "en_cours" {
                return h;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("mise à jour toujours en cours");
    }
}

async fn banc(avec_cle: bool) -> Banc {
    let github = faux_github().await;
    let dossier = tempfile::tempdir().unwrap();
    let installation = dossier.path().join("opt");
    std::fs::create_dir_all(installation::bin(&installation)).unwrap();
    std::fs::write(installation::bin(&installation).join("quai"), "ancien quai").unwrap();
    std::fs::write(
        installation::bin(&installation).join("quai-proxy"),
        "ancien proxy",
    )
    .unwrap();
    let cle = dossier.path().join("minisign.pub");
    if avec_cle {
        std::fs::write(&cle, ex::CLE).unwrap();
    }
    let base = dossier.path().join("var").join("quai.db");
    std::fs::create_dir_all(base.parent().unwrap()).unwrap();
    let sortie = Arc::new(AtomicUsize::new(0));
    let s = sortie.clone();
    let proxy = Arc::new(FauxProxy::default());
    let url = github.url.clone();
    let e = env_etat(
        move |c| {
            c.github_api_url = url;
            c.installation = installation;
            c.cle_publique = cle;
            c.base = base;
        },
        Some(proxy.clone()),
        move |st| {
            st.avec_maj(|m| {
                m.avec_cible(Some(ex::CIBLE));
                m.avec_delai_proxy(Duration::from_millis(300));
                m.avec_sortie(Arc::new(move || {
                    s.fetch_add(1, Ordering::SeqCst);
                }));
            })
        },
    )
    .await;
    Banc {
        e,
        github,
        dossier,
        sortie,
        proxy,
    }
}

fn copies(d: &Path) -> usize {
    std::fs::read_dir(d.join("var").join("maj"))
        .map(|r| r.count())
        .unwrap_or_default()
}

#[tokio::test]
async fn versions_publiees_puis_mise_a_jour_jusqu_au_redemarrage() {
    let b = banc(true).await;
    let v = b.e.get("lecteur", "/update").await.json();
    assert_eq!(v["current"], env!("CARGO_PKG_VERSION"));
    assert_eq!(v["enabled"], true, "{v}");
    assert_eq!(v["latest"], Value::Null);
    assert_eq!(v["checked_at"], Value::Null);
    let r =
        b.e.post(
            "admin",
            "/update",
            json!({"version": "9.9.9", "confirm": true}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CONFLICT);
    assert_eq!(r.json()["error"], "update_unknown");
    let v = b.e.post("admin", "/update/check", json!({})).await.json();
    assert_eq!(v["latest"]["version"], "9.9.9");
    assert_eq!(v["latest"]["notes"], "Nouveautés de la 9.9.9");
    assert_eq!(v["releases"].as_array().unwrap().len(), 1);
    assert_eq!(v["check_error"], Value::Null);
    let r =
        b.e.post("admin", "/update", json!({"version": "9.9.9"}))
            .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    let r =
        b.e.post(
            "admin",
            "/update",
            json!({"version": "0.0.1", "confirm": true}),
        )
        .await;
    assert_eq!(r.json()["error"], "update_not_newer");
    let r =
        b.e.post(
            "admin",
            "/update",
            json!({"version": "9.9.9", "confirm": true}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::ACCEPTED, "{}", r.texte());
    assert_eq!(r.json()["in_progress"]["to"], "9.9.9");
    let h = b.attendre_fin().await;
    assert_eq!(h["state"], "redemarrage", "{h}");
    for _ in 0..200 {
        if b.sortie.load(Ordering::SeqCst) > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(h["from"], env!("CARGO_PKG_VERSION"));
    assert_eq!(h["name"], "admin");
    assert_eq!(b.sortie.load(Ordering::SeqCst), 1);
    assert!(b.lire("quai").contains("quai 9.9.9"));
    assert_eq!(b.lire("quai.prev"), "ancien quai");
    assert_eq!(b.lire("quai-proxy"), "ancien proxy");
    assert!(b.lire("quai-proxy.new").contains("quai-proxy 9.9.9"));
    assert!(b.installation().join("essai").exists());
    assert_eq!(copies(b.dossier.path()), 1, "{h}");
    assert!(
        h["state_copy"]
            .as_str()
            .unwrap()
            .ends_with("-avant-9.9.9.db")
    );
    let journal = b.e.get("admin", "/audit").await.json();
    assert_eq!(journal["entries"][0]["action"], "update.start");
    assert_eq!(journal["entries"][0]["details"]["to"], "9.9.9");
    let essai = Essai {
        id: h["id"].as_i64().unwrap(),
        de: env!("CARGO_PKG_VERSION").into(),
        vers: "9.9.9".into(),
    };
    *b.proxy.version.lock().unwrap() = "9.9.9".into();
    super::confirmer(&b.e.state, &essai).await;
    let h = b.historique().await;
    assert_eq!(h["state"], "reussie");
    assert_eq!(h["proxy"], "reussi");
    assert!(h["finished_at"].is_string());
    assert!(b.lire("quai-proxy").contains("quai-proxy 9.9.9"));
    assert_eq!(b.lire("quai-proxy.prev"), "ancien proxy");
    assert_eq!(b.proxy.redemarrages.load(Ordering::SeqCst), 1);
    assert!(!b.installation().join("essai").exists());
}

#[tokio::test]
async fn signature_alteree_rien_n_est_remplace() {
    let b = banc(true).await;
    let mut sommes = ex::SOMMES_SIGNEES.to_vec();
    sommes[0] = if sommes[0] == b'0' { b'1' } else { b'0' };
    b.github.poser("/telecharger/SHA256SUMS", 200, sommes);
    b.e.post("admin", "/update/check", json!({})).await;
    let r =
        b.e.post(
            "admin",
            "/update",
            json!({"version": "9.9.9", "confirm": true}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::ACCEPTED);
    let h = b.attendre_fin().await;
    assert_eq!(h["state"], "echec");
    assert!(h["message"].as_str().unwrap().contains("signature"), "{h}");
    assert_eq!(b.sortie.load(Ordering::SeqCst), 0);
    assert_eq!(b.lire("quai"), "ancien quai");
    assert!(!b.bin().join("quai.new").exists());
    assert!(!b.installation().join("essai").exists());
    assert_eq!(
        b.e.get("admin", "/update").await.json()["in_progress"],
        Value::Null
    );
}

#[tokio::test]
async fn archive_alteree_refusee_avant_extraction() {
    let b = banc(true).await;
    let mut archive = ex::ARCHIVE.to_vec();
    archive.push(0);
    b.github.poser(
        &format!("/telecharger/{}", paquet::archive(ex::V, ex::CIBLE)),
        200,
        archive,
    );
    b.e.post("admin", "/update/check", json!({})).await;
    b.e.post(
        "admin",
        "/update",
        json!({"version": "9.9.9", "confirm": true}),
    )
    .await;
    let h = b.attendre_fin().await;
    assert_eq!(h["state"], "echec");
    assert!(h["message"].as_str().unwrap().contains("empreinte"), "{h}");
    assert!(!b.bin().join("quai.new").exists());
    assert_eq!(copies(b.dossier.path()), 0);
}

#[tokio::test]
async fn sans_cle_publique_mise_a_jour_indisponible() {
    let b = banc(false).await;
    let v = b.e.get("admin", "/update").await.json();
    assert_eq!(v["enabled"], false);
    assert!(
        v["disabled_reason"].as_str().unwrap().contains("minisign"),
        "{v}"
    );
    let r = b.e.post("admin", "/update/check", json!({})).await;
    assert_eq!(r.statut, StatusCode::UNPROCESSABLE_ENTITY);
    let r =
        b.e.post(
            "admin",
            "/update",
            json!({"version": "9.9.9", "confirm": true}),
        )
        .await;
    assert_eq!(r.json()["error"], "update_unavailable");
}

#[tokio::test]
async fn github_injoignable_garde_la_liste_precedente() {
    let b = banc(true).await;
    b.e.post("admin", "/update/check", json!({})).await;
    b.github
        .poser("/repos/Plblsfr/plbls.fr/releases", 500, b"panne".to_vec());
    let v = b.e.post("admin", "/update/check", json!({})).await.json();
    assert!(v["check_error"].as_str().unwrap().contains("500"), "{v}");
    assert_eq!(v["latest"]["version"], "9.9.9");
}

#[tokio::test]
async fn retour_automatique_note_au_demarrage_de_l_ancienne_version() {
    let b = banc(true).await;
    b.e.post("admin", "/update/check", json!({})).await;
    b.e.post(
        "admin",
        "/update",
        json!({"version": "9.9.9", "confirm": true}),
    )
    .await;
    let h = b.attendre_fin().await;
    assert_eq!(h["state"], "redemarrage");
    let i = b.installation();
    std::fs::rename(i.join("essai"), i.join("retour")).unwrap();
    assert_eq!(super::au_demarrage(&b.e.state).await, None);
    let h = b.historique().await;
    assert_eq!(h["state"], "annulee");
    assert!(
        h["message"]
            .as_str()
            .unwrap()
            .contains("retour automatique"),
        "{h}"
    );
    assert!(!b.bin().join("quai-proxy.new").exists());
    assert!(!i.join("retour").exists());
}

#[tokio::test]
async fn mise_a_jour_interrompue_close_au_demarrage() {
    let b = banc(true).await;
    let id = super::depot::creer(b.e.state.base(), "0.1.0", "9.9.9", "s", "n")
        .await
        .unwrap();
    assert_eq!(super::au_demarrage(&b.e.state).await, None);
    let h = b.historique().await;
    assert_eq!(h["id"], id);
    assert_eq!(h["state"], "echec");
    assert!(h["message"].as_str().unwrap().contains("interrompue"));
}

#[tokio::test]
async fn proxy_qui_ne_revient_pas_retrouve_son_ancien_binaire() {
    let b = banc(true).await;
    std::fs::write(paquet::nouveau(&b.bin(), "quai-proxy"), "nouveau proxy").unwrap();
    *b.proxy.version.lock().unwrap() = "0.1.0".into();
    let id = super::depot::creer(b.e.state.base(), "0.1.0", "9.9.9", "s", "n")
        .await
        .unwrap();
    super::promouvoir_proxy(&b.e.state, id, "9.9.9").await;
    let h = b.historique().await;
    assert_eq!(h["proxy"], "annule");
    assert!(
        h["message"]
            .as_str()
            .unwrap()
            .contains("ancien binaire remis")
    );
    assert_eq!(b.lire("quai-proxy"), "ancien proxy");
    assert_eq!(b.proxy.redemarrages.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn proxy_arrete_garde_le_nouveau_binaire_pour_son_prochain_demarrage() {
    let b = banc(true).await;
    std::fs::write(paquet::nouveau(&b.bin(), "quai-proxy"), "nouveau proxy").unwrap();
    b.proxy.absent.store(true, Ordering::SeqCst);
    let id = super::depot::creer(b.e.state.base(), "0.1.0", "9.9.9", "s", "n")
        .await
        .unwrap();
    super::promouvoir_proxy(&b.e.state, id, "9.9.9").await;
    assert_eq!(b.historique().await["proxy"], "non_demarre");
    assert_eq!(b.lire("quai-proxy"), "nouveau proxy");
}

#[test]
fn depot_github() {
    for bon in ["Plblsfr/plbls.fr", "a-b/c_d.e"] {
        assert!(super::depot_valide(bon), "{bon}");
    }
    for faux in ["", "a", "a/", "/b", "a/b/c", "a/b?x", "a b/c", "a/b#c"] {
        assert!(!super::depot_valide(faux), "{faux}");
    }
}
