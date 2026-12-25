use axum::http::StatusCode;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::{
    garde::Garde,
    routes,
    testutil::{Env, appel_sur, env},
    traitement::traiter_suivant,
};

const N1: &str = "00000000-0000-4000-8000-000000000001";

fn sha(o: &[u8]) -> String {
    Sha256::digest(o)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn contenu(graine: u8, taille: usize) -> Vec<u8> {
    (0..taille)
        .map(|i| (i as u8).wrapping_mul(31).wrapping_add(graine))
        .collect()
}

async fn televerser(e: &Env, qui: &str, octets: &[u8], genre: &str, extra: Value) -> Value {
    let mut corps = json!({
        "sha256": sha(octets), "name": "IMG_1.jpg", "size": octets.len(), "type": genre,
    });
    for (k, v) in extra.as_object().unwrap() {
        corps[k] = v.clone();
    }
    let r = e.envoyer(qui, "POST", "/uploads", &corps).await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    let id = r.json()["upload"]["id"].as_str().unwrap().to_string();
    let mut offset = 0;
    for morceau in octets.chunks(3 << 20) {
        let r = e
            .brut(
                qui,
                "PUT",
                &format!("/uploads/{id}?offset={offset}"),
                morceau.to_vec(),
            )
            .await;
        assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
        offset += morceau.len();
        assert_eq!(r.json()["offset"], offset);
    }
    let r = e
        .envoyer(qui, "POST", &format!("/uploads/{id}/complete"), &json!({}))
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    assert_eq!(r.json()["state"], "processing");
    r.json()
}

async fn traiter_tout(e: &Env) {
    while traiter_suivant(&e.state).await.unwrap() {}
}

fn ids(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x["id"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn chaque_route_protegee_refuse_sans_session_et_sans_permission() {
    let Some(e) = env().await else { return };
    let mut protegees = 0;
    for (route, _) in routes::table() {
        let chemin = route
            .chemin
            .replace("{id}", N1)
            .replace("{media}", N1)
            .replace("{share}", N1)
            .replace("{device}", "pixel");
        let m = route.methode.as_str();
        let appel = |qui: Option<&'static str>| appel_sur(&e.app, qui, m, &chemin);
        match route.garde {
            Garde::Droit(d) => {
                protegees += 1;
                for qui in [None, Some("invalide")] {
                    assert_eq!(
                        appel(qui).await.statut,
                        StatusCode::UNAUTHORIZED,
                        "{m} {chemin} pour {qui:?}"
                    );
                }
                let r = appel(Some("personne")).await;
                assert_eq!(r.statut, StatusCode::FORBIDDEN, "{m} {chemin}");
                assert!(r.texte().contains(&d.nom()), "{m} {chemin} : {}", r.texte());
                let r = appel(Some("alice")).await;
                assert_ne!(r.statut, StatusCode::UNAUTHORIZED, "{m} {chemin}");
                assert_ne!(r.statut, StatusCode::FORBIDDEN, "{m} {chemin}");
            }
            Garde::Session(_) => {
                assert_eq!(appel(None).await.statut, StatusCode::UNAUTHORIZED);
                assert_eq!(appel(Some("personne")).await.statut, StatusCode::OK);
            }
            Garde::Public(_) => {
                assert_ne!(
                    appel(None).await.statut,
                    StatusCode::UNAUTHORIZED,
                    "{m} {chemin}"
                );
            }
        }
    }
    assert!(protegees >= 20);
}

#[tokio::test]
async fn envoi_par_morceaux_reprise_doublon_et_lecture_par_plages() {
    let Some(e) = env().await else { return };
    let octets = contenu(7, 5 * (1 << 20) + 123);
    let corps = json!({"sha256": sha(&octets), "name": "dossier/VID_1.mp4", "size": octets.len(), "type": "video/mp4"});
    let r = e.envoyer("alice", "POST", "/uploads", &corps).await;
    assert_eq!(r.statut, StatusCode::CREATED);
    let id = r.json()["upload"]["id"].as_str().unwrap().to_string();
    let r = e
        .brut("alice", "PUT", &format!("/uploads/{id}?offset=5"), vec![1])
        .await;
    assert_eq!(r.statut, StatusCode::CONFLICT);
    assert_eq!(r.json()["offset"], 0);
    let r = e
        .brut(
            "alice",
            "PUT",
            &format!("/uploads/{id}?offset=0"),
            octets[..1000].to_vec(),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK);
    let r = e.envoyer("alice", "POST", "/uploads", &corps).await;
    assert_eq!(r.statut, StatusCode::OK, "reprise de l'envoi existant");
    assert_eq!(r.json()["upload"]["id"], id.as_str());
    assert_eq!(r.json()["upload"]["offset"], 1000);
    assert_eq!(
        e.get("bruno", &format!("/uploads/{id}")).await.statut,
        StatusCode::NOT_FOUND
    );
    let r = e
        .envoyer(
            "alice",
            "POST",
            &format!("/uploads/{id}/complete"),
            &json!({}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CONFLICT);
    let r = e
        .brut(
            "alice",
            "PUT",
            &format!("/uploads/{id}?offset=1000"),
            octets[1000..].to_vec(),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let r = e
        .envoyer(
            "alice",
            "POST",
            &format!("/uploads/{id}/complete"),
            &json!({}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    let m = r.json();
    assert_eq!(m["id"], id.as_str());
    assert_eq!(m["name"], "VID_1.mp4");
    assert_eq!(m["kind"], "video");
    let r = e.get("alice", &format!("/media/{id}/original")).await;
    assert_eq!(r.statut, StatusCode::CONFLICT);

    let avant = e.get("alice", "/processing").await.json();
    assert_eq!(
        (avant["remaining"].as_i64(), avant["queue"].as_i64()),
        (Some(1), Some(1))
    );
    assert_eq!(e.get("bruno", "/processing").await.json()["remaining"], 0);
    traiter_tout(&e).await;
    assert_eq!(e.get("alice", "/processing").await.json()["remaining"], 0);
    let m = e.get("alice", &format!("/media/{id}")).await.json();
    assert_eq!(m["state"], "ready");
    assert!(!e.state.config().envois.join(&id).exists());
    let stocke = e
        .objets
        .lock()
        .unwrap()
        .get(&format!("/pellicule/m/{id}/o"))
        .cloned()
        .unwrap();
    assert_eq!(stocke.len(), octets.len() + 6 * 16);
    assert!(!stocke.windows(64).any(|w| w == &octets[..64]));

    let r = e.get("alice", &format!("/media/{id}/original")).await;
    assert_eq!(r.statut, StatusCode::OK);
    assert_eq!(r.corps, octets);
    assert_eq!(r.entetes["accept-ranges"], "bytes");
    assert!(
        r.entetes["content-disposition"]
            .to_str()
            .unwrap()
            .contains("VID_1.mp4")
    );
    for (plage, a, b) in [
        ("bytes=0-9", 0, 9),
        ("bytes=1048570-1048590", 1_048_570, 1_048_590),
        ("bytes=-5", octets.len() - 5, octets.len() - 1),
        ("bytes=1000-", 1000, octets.len() - 1),
    ] {
        let r = e
            .avec_entete("alice", &format!("/media/{id}/original"), "range", plage)
            .await;
        assert_eq!(r.statut, StatusCode::PARTIAL_CONTENT, "{plage}");
        assert_eq!(r.corps, &octets[a..=b], "{plage}");
        assert_eq!(
            r.entetes["content-range"],
            format!("bytes {a}-{b}/{}", octets.len()).as_str()
        );
    }
    let r = e
        .avec_entete(
            "alice",
            &format!("/media/{id}/original"),
            "range",
            "bytes=99999999-",
        )
        .await;
    assert_eq!(r.statut, StatusCode::RANGE_NOT_SATISFIABLE);
    assert_eq!(
        e.get("bruno", &format!("/media/{id}/original"))
            .await
            .statut,
        StatusCode::NOT_FOUND
    );

    let r = e.envoyer("alice", "POST", "/uploads", &corps).await;
    assert_eq!(r.statut, StatusCode::OK);
    assert_eq!(r.json()["media"]["id"], id.as_str());
    assert!(r.json()["upload"].is_null());
    let r = e.envoyer("bruno", "POST", "/uploads", &corps).await;
    assert_eq!(
        r.statut,
        StatusCode::CREATED,
        "chaque compte a sa photothèque"
    );
}

#[tokio::test]
async fn envoi_refuse_si_l_empreinte_ne_correspond_pas() {
    let Some(e) = env().await else { return };
    for corps in [
        json!({"sha256": "abc", "name": "a.jpg", "size": 3, "type": "image/jpeg"}),
        json!({"sha256": sha(b"x"), "name": "a.svg", "size": 1, "type": "image/svg+xml"}),
        json!({"sha256": sha(b"x"), "name": "a.jpg", "size": 0, "type": "image/jpeg"}),
        json!({"sha256": sha(b"x"), "name": " ", "size": 1, "type": "image/jpeg"}),
    ] {
        let r = e.envoyer("alice", "POST", "/uploads", &corps).await;
        assert_eq!(r.statut, StatusCode::BAD_REQUEST, "{corps}");
    }
    let corps = json!({"sha256": sha(b"abc"), "name": "a.jpg", "size": 3, "type": "image/jpeg"});
    let id = e.envoyer("alice", "POST", "/uploads", &corps).await.json()["upload"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let r = e
        .brut(
            "alice",
            "PUT",
            &format!("/uploads/{id}?offset=0"),
            b"abcd".to_vec(),
        )
        .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    e.brut(
        "alice",
        "PUT",
        &format!("/uploads/{id}?offset=0"),
        b"abd".to_vec(),
    )
    .await;
    let r = e
        .envoyer(
            "alice",
            "POST",
            &format!("/uploads/{id}/complete"),
            &json!({}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        e.get("alice", &format!("/uploads/{id}")).await.statut,
        StatusCode::NOT_FOUND
    );
    assert!(!e.state.config().envois.join(&id).exists());
}

#[tokio::test]
async fn photo_reelle_traitee_avec_miniature_et_metadonnees() {
    let Some(e) = env().await else { return };
    let dossier = tempfile::tempdir().unwrap();
    let photo = dossier.path().join("a.jpg");
    let cree = std::process::Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=640x480",
            "-frames:v",
            "1",
        ])
        .arg(&photo)
        .status()
        .is_ok_and(|s| s.success())
        && std::process::Command::new("exiftool")
            .args([
                "-q",
                "-overwrite_original",
                "-DateTimeOriginal=2021:06:01 08:00:00",
                "-OffsetTimeOriginal=+02:00",
            ])
            .arg(&photo)
            .status()
            .is_ok_and(|s| s.success());
    if !cree {
        eprintln!("ignoré : ffmpeg ou exiftool absent");
        return;
    }
    let octets = std::fs::read(&photo).unwrap();
    let m = televerser(
        &e,
        "alice",
        &octets,
        "image/jpeg",
        json!({"taken_at": "2025-01-01T00:00:00Z"}),
    )
    .await;
    let id = m["id"].as_str().unwrap();
    traiter_tout(&e).await;
    let m = e.get("alice", &format!("/media/{id}")).await.json();
    assert_eq!(m["state"], "ready");
    assert_eq!(m["thumbnail"], true);
    assert_eq!(m["preview"], true);
    assert_eq!(m["playable"], false);
    assert_eq!(
        (m["width"].as_i64(), m["height"].as_i64()),
        (Some(640), Some(480))
    );
    assert_eq!(m["taken_at"], "2021-06-01T06:00:00Z");
    for v in ["thumbnail", "preview"] {
        let r = e.get("alice", &format!("/media/{id}/{v}")).await;
        assert_eq!(r.statut, StatusCode::OK);
        assert_eq!(r.entetes["content-type"], "image/webp");
        assert_eq!(&r.corps[8..12], b"WEBP");
        assert!(
            r.entetes["cache-control"]
                .to_str()
                .unwrap()
                .contains("immutable")
        );
    }
    assert_eq!(
        e.get("alice", &format!("/media/{id}/video")).await.statut,
        StatusCode::NOT_FOUND
    );

    use base64::{Engine, engine::general_purpose::STANDARD};
    let chemin = format!("/media/{id}/edits");
    let reglages =
        json!({"exposure": 20, "strokes": [{"tool": "erase"}], "notes": [{"tool": "pen"}]});
    let depot = json!({"edits": reglages, "rotation": 90, "image": STANDARD.encode(&octets)});
    assert_eq!(
        e.get("alice", &format!("/media/{id}/edited")).await.statut,
        StatusCode::NOT_FOUND
    );
    let m = e.envoyer("alice", "PUT", &chemin, &depot).await.json();
    assert_eq!(m["edits"], json!({"exposure": 20}));
    assert_eq!(m["rotation"], 90);
    let premier = m["rendered"].as_str().unwrap().to_string();
    assert_eq!(e.get("alice", &chemin).await.json()["edits"], reglages);
    for v in ["edited", "edited/thumbnail"] {
        let r = e.get("alice", &format!("/media/{id}/{v}")).await;
        assert_eq!(r.statut, StatusCode::OK);
        assert_eq!(&r.corps[8..12], b"WEBP");
        let r = e.get("bruno", &format!("/media/{id}/{v}")).await;
        assert_eq!(r.statut, StatusCode::NOT_FOUND);
    }
    for (qui, corps, statut) in [
        ("bruno", depot.clone(), StatusCode::NOT_FOUND),
        (
            "alice",
            json!({"edits": {}, "rotation": 0, "image": STANDARD.encode("#EXTM3U")}),
            StatusCode::BAD_REQUEST,
        ),
        (
            "alice",
            json!({"edits": {"x": "a".repeat(300_000)}, "rotation": 0, "image": depot["image"]}),
            StatusCode::BAD_REQUEST,
        ),
    ] {
        assert_eq!(e.envoyer(qui, "PUT", &chemin, &corps).await.statut, statut);
    }
    assert_eq!(e.get("bruno", &chemin).await.statut, StatusCode::NOT_FOUND);

    let media = format!("/media/{id}");
    let ancienne_app = json!({"edits": {"brightness": 5}});
    let r = e.envoyer("alice", "PATCH", &media, &ancienne_app).await;
    assert_eq!(r.statut, StatusCode::CONFLICT);
    let m = e.envoyer("alice", "PUT", &chemin, &depot).await.json();
    assert_ne!(m["rendered"], premier.as_str());
    let rendus = |e: &Env| {
        let o = e.objets.lock().unwrap();
        o.keys()
            .filter(|k| k.contains("/r-") || k.contains("/s-"))
            .count()
    };
    assert_eq!(rendus(&e), 2);
    let r = e
        .envoyer(
            "alice",
            "PATCH",
            &media,
            &json!({"edits": null, "rotation": 0}),
        )
        .await
        .json();
    assert_eq!((&r["edits"], &r["rendered"]), (&Value::Null, &Value::Null));
    assert_eq!(rendus(&e), 0);
    let r = e.get("alice", &format!("/media/{id}/original")).await;
    assert_eq!(r.corps, octets);

    e.envoyer("alice", "PUT", &chemin, &depot).await;
    for _ in 0..2 {
        e.appel(Some("alice"), "DELETE", &media).await;
    }
    assert_eq!(rendus(&e), 0);
}

#[tokio::test]
async fn chronologie_filtres_corbeille_et_suppression_definitive() {
    let Some(e) = env().await else { return };
    let mut ids_crees = vec![];
    for i in 0..5u8 {
        let m = televerser(
            &e,
            "alice",
            &contenu(i, 100),
            "image/png",
            json!({"taken_at": format!("2024-0{}-01T12:00:00Z", i + 1)}),
        )
        .await;
        ids_crees.push(m["id"].as_str().unwrap().to_string());
    }
    traiter_tout(&e).await;
    let r = e.get("alice", "/media?limit=2").await.json();
    assert_eq!(
        ids(&r["media"]),
        [ids_crees[4].clone(), ids_crees[3].clone()]
    );
    let suite = r["next"].as_str().unwrap();
    let r = e
        .get("alice", &format!("/media?limit=2&cursor={suite}"))
        .await
        .json();
    assert_eq!(
        ids(&r["media"]),
        [ids_crees[2].clone(), ids_crees[1].clone()]
    );
    let r = e
        .get(
            "alice",
            "/media?from=2024-02-01T00:00:00Z&to=2024-04-01T00:00:00Z",
        )
        .await
        .json();
    assert_eq!(
        ids(&r["media"]),
        [ids_crees[2].clone(), ids_crees[1].clone()]
    );
    assert!(r["next"].is_null());
    assert!(
        e.get("bruno", "/media").await.json()["media"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        e.get("alice", "/media?filter=x").await.statut,
        StatusCode::BAD_REQUEST
    );

    let (a, b, c) = (&ids_crees[0], &ids_crees[1], &ids_crees[2]);
    let r = e
        .envoyer(
            "alice",
            "PATCH",
            &format!("/media/{a}"),
            &json!({"favorite": true, "rotation": 90}),
        )
        .await;
    assert_eq!(r.json()["favorite"], true);
    assert_eq!(r.json()["rotation"], 90);
    let r = e
        .envoyer(
            "alice",
            "PATCH",
            &format!("/media/{a}"),
            &json!({"rotation": 45}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    let retouche = json!({"crop": [0.1, 0.2, 0.5, 0.5], "brightness": 20, "contrast": 0, "saturation": -10, "filter": "sepia"});
    let r = e
        .envoyer(
            "alice",
            "PATCH",
            &format!("/media/{a}"),
            &json!({"edits": retouche}),
        )
        .await;
    assert_eq!(r.json()["edits"], retouche);
    assert_eq!(r.json()["rotation"], 90);
    for mauvais in [
        json!({"crop": [0.6, 0.0, 0.5, 1.0]}),
        json!({"brightness": 150}),
        json!({"filter": "x"}),
        json!({"flou": 3}),
    ] {
        let r = e
            .envoyer(
                "alice",
                "PATCH",
                &format!("/media/{a}"),
                &json!({"edits": mauvais}),
            )
            .await;
        assert_eq!(r.statut, StatusCode::BAD_REQUEST, "{mauvais}");
    }
    let r = e
        .envoyer(
            "alice",
            "PATCH",
            &format!("/media/{a}"),
            &json!({"favorite": false}),
        )
        .await;
    assert_eq!(r.json()["edits"], retouche);
    let r = e
        .envoyer(
            "alice",
            "PATCH",
            &format!("/media/{a}"),
            &json!({"edits": {"crop": [0, 0, 1, 1], "brightness": 0}, "favorite": true}),
        )
        .await;
    assert_eq!(r.json()["edits"], Value::Null);
    let r = e
        .envoyer(
            "alice",
            "PATCH",
            &format!("/media/{a}"),
            &json!({"edits": retouche}),
        )
        .await;
    assert_eq!(r.json()["edits"], retouche);
    let r = e
        .envoyer(
            "alice",
            "PATCH",
            &format!("/media/{a}"),
            &json!({"edits": null}),
        )
        .await;
    assert_eq!(r.json()["edits"], Value::Null);
    let r = e
        .envoyer(
            "bruno",
            "PATCH",
            &format!("/media/{a}"),
            &json!({"favorite": false}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
    e.envoyer(
        "alice",
        "PATCH",
        &format!("/media/{b}"),
        &json!({"archived": true}),
    )
    .await;
    assert_eq!(
        ids(&e.get("alice", "/media?filter=favorites").await.json()["media"]),
        [a.as_str()]
    );
    assert_eq!(
        ids(&e.get("alice", "/media?filter=archive").await.json()["media"]),
        [b.as_str()]
    );
    assert_eq!(
        e.get("alice", "/media").await.json()["media"]
            .as_array()
            .unwrap()
            .len(),
        4
    );

    assert_eq!(
        e.appel(Some("alice"), "DELETE", &format!("/media/{c}"))
            .await
            .statut,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        ids(&e.get("alice", "/media?filter=trash").await.json()["media"]),
        [c.as_str()]
    );
    let r = e
        .envoyer("alice", "POST", &format!("/media/{c}/restore"), &json!({}))
        .await;
    assert!(r.json()["deleted_at"].is_null());
    e.appel(Some("alice"), "DELETE", &format!("/media/{c}"))
        .await;
    e.appel(Some("alice"), "DELETE", &format!("/media/{b}"))
        .await;
    assert!(
        e.objets
            .lock()
            .unwrap()
            .contains_key(&format!("/pellicule/m/{c}/o"))
    );
    assert_eq!(
        e.appel(Some("alice"), "DELETE", &format!("/media/{c}"))
            .await
            .statut,
        StatusCode::NO_CONTENT
    );
    assert!(
        !e.objets
            .lock()
            .unwrap()
            .contains_key(&format!("/pellicule/m/{c}/o"))
    );
    assert_eq!(
        e.get("alice", &format!("/media/{c}")).await.statut,
        StatusCode::NOT_FOUND
    );
    let r = e.appel(Some("alice"), "DELETE", "/trash").await;
    assert_eq!(r.json()["deleted"], 1);
    assert!(
        e.get("alice", "/media?filter=trash").await.json()["media"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    sqlx::query("UPDATE medias SET supprime_le = now() - interval '31 days' WHERE id = $1::uuid")
        .bind(a)
        .execute(e.state.pool())
        .await
        .unwrap();
    assert_eq!(crate::corbeille::purger(&e.state).await.unwrap(), 1);
    assert_eq!(e.objets.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn suppressions_du_telephone_confirmees_au_dela_du_seuil() {
    let Some(e) = env().await else { return };
    let mut sources = vec![];
    for i in 0..52u32 {
        let octets = format!("photo {i}").into_bytes();
        televerser(
            &e,
            "alice",
            &octets,
            "image/jpeg",
            json!({"device": "pixel", "source_id": i.to_string()}),
        )
        .await;
        sources.push(i.to_string());
    }
    let autre = televerser(
        &e,
        "alice",
        b"tablette",
        "image/jpeg",
        json!({"device": "tablette", "source_id": "1"}),
    )
    .await;
    let revision: i64 = e.get("alice", "/sync").await.json()["revision"]
        .as_i64()
        .unwrap();
    let r = e
        .envoyer(
            "alice",
            "POST",
            "/devices/pixel/removed",
            &json!({"source_ids": sources}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CONFLICT);
    assert_eq!(r.json()["count"], 52);
    let r = e
        .envoyer(
            "alice",
            "POST",
            "/devices/pixel/removed",
            &json!({"source_ids": ["1", "2"]}),
        )
        .await;
    assert_eq!(r.json()["trashed"], 2);
    let r = e
        .envoyer(
            "alice",
            "POST",
            "/devices/pixel/removed",
            &json!({"source_ids": sources, "confirm": true}),
        )
        .await;
    assert_eq!(r.json()["trashed"], 50);
    let r = e
        .envoyer(
            "bruno",
            "POST",
            "/devices/pixel/removed",
            &json!({"source_ids": ["3"]}),
        )
        .await;
    assert_eq!(r.json()["trashed"], 0);
    let r = e
        .get("alice", &format!("/sync?since={revision}"))
        .await
        .json();
    assert_eq!(r["media"].as_array().unwrap().len(), 52);
    assert!(
        r["media"]
            .as_array()
            .unwrap()
            .iter()
            .all(|m| !m["deleted_at"].is_null() && m["device"] == "pixel")
    );
    assert_eq!(
        e.get(
            "alice",
            &format!("/media/{}", autre["id"].as_str().unwrap())
        )
        .await
        .json()["deleted_at"],
        Value::Null
    );
}

#[tokio::test]
async fn albums_partages_en_lecture_et_en_ajout() {
    let Some(e) = env().await else { return };
    let a1 = televerser(&e, "alice", b"a1", "image/jpeg", json!({})).await["id"]
        .as_str()
        .unwrap()
        .to_string();
    let a2 = televerser(&e, "alice", b"a2", "image/jpeg", json!({})).await["id"]
        .as_str()
        .unwrap()
        .to_string();
    let b1 = televerser(&e, "bruno", b"b1", "image/jpeg", json!({})).await["id"]
        .as_str()
        .unwrap()
        .to_string();
    traiter_tout(&e).await;
    let r = e
        .envoyer(
            "alice",
            "POST",
            "/albums",
            &json!({"id": N1, "name": "  Vacances "}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED);
    assert_eq!(r.json()["name"], "Vacances");
    assert_eq!(r.json()["role"], "owner");
    assert_eq!(
        e.envoyer("alice", "POST", "/albums", &json!({"id": N1, "name": "x"}))
            .await
            .statut,
        StatusCode::OK
    );
    let r = e
        .envoyer(
            "alice",
            "POST",
            &format!("/albums/{N1}/media"),
            &json!({"ids": [a1, a2, b1]}),
        )
        .await;
    assert_eq!(
        r.json()["added"],
        2,
        "les médias d'autrui ne s'ajoutent pas"
    );
    assert_eq!(
        e.get("bruno", &format!("/albums/{N1}")).await.statut,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        e.get("bruno", &format!("/media/{a1}/original"))
            .await
            .statut,
        StatusCode::NOT_FOUND
    );

    let r = e
        .envoyer(
            "alice",
            "POST",
            &format!("/albums/{N1}/shares"),
            &json!({"email": "Bruno@X.fr", "role": "read"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    let partage = r.json()["id"].as_str().unwrap().to_string();
    assert_eq!(
        e.envoyer(
            "alice",
            "POST",
            &format!("/albums/{N1}/shares"),
            &json!({"email": "alice@x.fr", "role": "read"})
        )
        .await
        .statut,
        StatusCode::BAD_REQUEST
    );
    let r = e.get("bruno", "/albums").await.json();
    assert_eq!(r[0]["role"], "read");
    assert_eq!(r[0]["count"], 2);
    let r = e.get("bruno", &format!("/albums/{N1}")).await.json();
    assert_eq!(r["media"].as_array().unwrap().len(), 2);
    assert!(r["shares"].as_array().unwrap().is_empty());
    assert_eq!(
        e.get("bruno", &format!("/media/{a1}/original"))
            .await
            .statut,
        StatusCode::OK
    );
    assert_eq!(
        e.get("chloe", &format!("/media/{a1}/original"))
            .await
            .statut,
        StatusCode::NOT_FOUND
    );
    let r = e
        .envoyer(
            "bruno",
            "POST",
            &format!("/albums/{N1}/media"),
            &json!({"ids": [b1]}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::FORBIDDEN);
    assert_eq!(
        e.envoyer(
            "bruno",
            "PATCH",
            &format!("/albums/{N1}"),
            &json!({"name": "y"})
        )
        .await
        .statut,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        e.envoyer(
            "bruno",
            "PATCH",
            &format!("/media/{a1}"),
            &json!({"favorite": true})
        )
        .await
        .statut,
        StatusCode::FORBIDDEN
    );

    e.envoyer(
        "alice",
        "POST",
        &format!("/albums/{N1}/shares"),
        &json!({"email": "bruno@x.fr", "role": "add"}),
    )
    .await;
    let r = e
        .envoyer(
            "bruno",
            "POST",
            &format!("/albums/{N1}/media"),
            &json!({"ids": [b1]}),
        )
        .await;
    assert_eq!(r.json()["added"], 1);
    assert_eq!(
        e.get("alice", &format!("/media/{b1}/original"))
            .await
            .statut,
        StatusCode::OK
    );
    assert_eq!(
        e.appel(Some("bruno"), "DELETE", &format!("/albums/{N1}/media/{a1}"))
            .await
            .statut,
        StatusCode::NOT_FOUND
    );
    let r = e
        .envoyer(
            "alice",
            "PATCH",
            &format!("/albums/{N1}"),
            &json!({"cover_id": b1}),
        )
        .await;
    assert_eq!(r.json()["cover_id"], b1.as_str());

    e.appel(Some("alice"), "DELETE", &format!("/media/{a2}"))
        .await;
    assert_eq!(
        e.get("bruno", &format!("/albums/{N1}")).await.json()["media"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        e.get("bruno", &format!("/media/{a2}")).await.statut,
        StatusCode::NOT_FOUND
    );

    let r = e.get("alice", &format!("/albums/{N1}")).await.json();
    assert_eq!(r["shares"][0]["email"], "bruno@x.fr");
    assert_eq!(
        e.appel(
            Some("bruno"),
            "DELETE",
            &format!("/albums/{N1}/shares/{partage}")
        )
        .await
        .statut,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        e.get("bruno", &format!("/albums/{N1}")).await.statut,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        e.appel(Some("bruno"), "DELETE", &format!("/albums/{N1}"))
            .await
            .statut,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        e.appel(Some("alice"), "DELETE", &format!("/albums/{N1}"))
            .await
            .statut,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        e.get("alice", &format!("/media/{a1}")).await.statut,
        StatusCode::OK
    );
}

#[tokio::test]
async fn recherche_frise_souvenirs_analyse_personnes_et_billet_video() {
    let Some(e) = env().await else { return };
    let il_y_a_un_an = (chrono::Utc::now() - chrono::Months::new(12))
        .format("%Y-%m-%dT11:00:00Z")
        .to_string();
    let mut m = vec![];
    for (i, date) in [
        "2024-08-15T10:00:00Z",
        "2024-08-16T10:00:00Z",
        "2023-02-01T10:00:00Z",
        il_y_a_un_an.as_str(),
    ]
    .iter()
    .enumerate()
    {
        let r = televerser(
            &e,
            "alice",
            &contenu(40 + i as u8, 120),
            "image/png",
            json!({ "taken_at": date }),
        )
        .await;
        m.push(r["id"].as_str().unwrap().to_string());
    }
    traiter_tout(&e).await;

    let r = e.get("alice", "/analysis/pending?limit=2").await.json();
    assert_eq!(r["remaining"], 4);
    assert_eq!(r["media"].as_array().unwrap().len(), 2);

    let visage = |v: f32| json!({ "box": [0.1, 0.2, 0.3, 0.3], "embedding": (0..128).map(|i| if i == 0 { 1.0 } else { v }).collect::<Vec<f32>>() });
    let r = e
        .envoyer(
            "alice",
            "PUT",
            &format!("/media/{}/analysis", m[0]),
            &json!({ "labels": [{ "label": "Plage", "score": 0.4 }, { "label": "forêt", "score": 0.2 }], "faces": [visage(0.0)] }),
        )
        .await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT, "{}", r.texte());
    let r = e
        .envoyer(
            "alice",
            "PUT",
            &format!("/media/{}/analysis", m[1]),
            &json!({ "labels": [{ "label": "chien", "score": 0.5 }, { "label": "château", "score": 0.3 }, { "label": "chat", "score": 0.09 }], "faces": [visage(0.01)] }),
        )
        .await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT);
    assert_eq!(
        e.envoyer(
            "bruno",
            "PUT",
            &format!("/media/{}/analysis", m[2]),
            &json!({})
        )
        .await
        .statut,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        e.envoyer(
            "alice",
            "PUT",
            &format!("/media/{}/analysis", m[2]),
            &json!({ "faces": [{ "box": [0, 0, 1, 1], "embedding": [1.0] }] })
        )
        .await
        .statut,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        e.get("alice", "/analysis/pending").await.json()["remaining"],
        2
    );

    let q = |t: &str| format!("/media?q={}", t.replace(' ', "%20"));
    assert_eq!(
        ids(&e.get("alice", &q("plage")).await.json()["media"]),
        [m[0].clone()]
    );
    assert_eq!(
        ids(&e.get("alice", &q("foret")).await.json()["media"]),
        [m[0].clone()]
    );
    assert_eq!(
        ids(&e.get("alice", &q("plages")).await.json()["media"]),
        [m[0].clone()]
    );
    assert!(
        e.get("alice", &q("pla")).await.json()["media"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        ids(&e.get("alice", &q("aout 2024")).await.json()["media"]),
        [m[1].clone(), m[0].clone()]
    );
    assert!(
        e.get("alice", &q("chat")).await.json()["media"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        ids(&e.get("alice", &q("chateaux")).await.json()["media"]),
        [m[1].clone()]
    );
    assert_eq!(
        ids(&e.get("alice", &q("chien 2023")).await.json()["media"]),
        Vec::<String>::new()
    );
    assert!(
        e.get("bruno", &q("plage")).await.json()["media"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    let gens = e.get("alice", "/people").await.json();
    let gens = gens["people"].as_array().unwrap();
    assert_eq!(gens.len(), 1, "{gens:?}");
    assert_eq!(gens[0]["count"], 2);
    let personne = gens[0]["id"].as_str().unwrap().to_string();
    let r = e
        .envoyer(
            "alice",
            "PATCH",
            &format!("/people/{personne}"),
            &json!({ "name": "Léa" }),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK);
    assert_eq!(
        ids(&e.get("alice", &q("lea")).await.json()["media"]),
        [m[1].clone(), m[0].clone()]
    );
    assert_eq!(
        ids(&e
            .get("alice", &format!("/media?person={personne}"))
            .await
            .json()["media"]),
        [m[1].clone(), m[0].clone()]
    );
    let infos = e
        .get("alice", &format!("/media/{}/analysis", m[0]))
        .await
        .json();
    assert_eq!(infos["labels"], json!(["plage", "forêt"]));
    assert_eq!(infos["faces"][0]["name"], "Léa");

    let r = e
        .envoyer(
            "alice",
            "PUT",
            &format!("/media/{}/analysis", m[2]),
            &json!({ "faces": [{ "box": [0.1, 0.1, 0.2, 0.2], "embedding": (0..128).map(|i| if i == 1 { 1.0 } else { 0.0 }).collect::<Vec<f32>>() }] }),
        )
        .await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT);
    let autre: String = sqlx::query_scalar("SELECT personne_id::text FROM visages v JOIN medias m ON m.id = v.media_id WHERE m.id::text = $1")
        .bind(&m[2])
        .fetch_one(e.state.pool())
        .await
        .unwrap();
    assert_ne!(autre, personne);
    let r = e
        .envoyer(
            "alice",
            "POST",
            &format!("/people/{autre}/merge"),
            &json!({ "into": personne }),
        )
        .await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT);
    assert_eq!(
        e.get("alice", &format!("/media?person={personne}"))
            .await
            .json()["media"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(
        e.envoyer(
            "bruno",
            "POST",
            &format!("/people/{personne}/merge"),
            &json!({ "into": personne })
        )
        .await
        .statut,
        StatusCode::BAD_REQUEST
    );

    let seul = |i: usize| {
        (0..128)
            .map(|k| if k == i { 1.0 } else { 0.0 })
            .collect::<Vec<f32>>()
    };
    let r = e
        .envoyer(
            "alice",
            "PUT",
            &format!("/media/{}/analysis", m[3]),
            &json!({ "faces": [visage(0.0), { "box": [0.5, 0.1, 0.2, 0.2], "embedding": seul(2) }] }),
        )
        .await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT);
    let ami: String = sqlx::query_scalar(
        "SELECT personne_id::text FROM visages WHERE media_id::text = $1 AND personne_id::text <> $2",
    )
    .bind(&m[3])
    .bind(&personne)
    .fetch_one(e.state.pool())
    .await
    .unwrap();
    let er = &e;
    let liste = move |url: String| async move { ids(&er.get("alice", &url).await.json()["media"]) };
    assert_eq!(
        liste(format!("/media?person={personne}&faces=solo"))
            .await
            .len(),
        3
    );
    assert_eq!(
        liste(format!("/media?person={personne}&faces=group")).await,
        [m[3].clone()]
    );
    assert_eq!(
        liste(format!("/media?person={personne},{ami}")).await,
        [m[3].clone()]
    );
    assert_eq!(
        e.get("alice", "/media?person=pas-un-id").await.statut,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        e.get("alice", "/media?faces=tous").await.statut,
        StatusCode::BAD_REQUEST
    );

    let r = e
        .envoyer(
            "alice",
            "PATCH",
            &format!("/people/{personne}"),
            &json!({ "hidden": true }),
        )
        .await
        .json();
    assert_eq!(
        (r["name"].as_str(), r["hidden"].as_bool()),
        (Some("Léa"), Some(true))
    );
    assert!(
        e.get("alice", "/people").await.json()["people"]
            .as_array()
            .unwrap()
            .iter()
            .all(|x| x["id"] != personne.as_str())
    );
    let caches = e.get("alice", "/people?hidden=true").await.json();
    assert_eq!(caches["people"][0]["id"], personne.as_str());
    assert_eq!(caches["people"][0]["hidden"], true);
    e.envoyer(
        "alice",
        "PATCH",
        &format!("/people/{personne}"),
        &json!({ "hidden": false }),
    )
    .await;
    assert_eq!(
        e.get("alice", "/people").await.json()["people"][0]["name"],
        "Léa"
    );

    let frise = e.get("alice", "/timeline").await.json();
    let mois: Vec<(String, i64)> = frise["months"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| {
            (
                x["month"].as_str().unwrap().to_string(),
                x["count"].as_i64().unwrap(),
            )
        })
        .collect();
    assert!(mois.contains(&("2024-08".into(), 2)), "{mois:?}");
    assert!(mois.contains(&("2023-02".into(), 1)));
    assert_eq!(e.get("alice", "/places").await.json()["places"], json!([]));
    assert_eq!(
        ids(&e.get("alice", "/memories").await.json()["media"]),
        [m[3].clone()]
    );

    sqlx::query("UPDATE medias SET latitude = 38.7077, longitude = -9.1365 WHERE id = $1::uuid")
        .bind(&m[0])
        .execute(e.state.pool())
        .await
        .unwrap();
    assert_eq!(crate::lieux::completer(e.state.pool()).await.unwrap(), 1);
    for chemin in [
        q("lisbonne"),
        q("Portugal"),
        q("15 août"),
        "/media?zone=38,-10,39,-9".to_string(),
    ] {
        let r = e.get("alice", &chemin).await.json();
        assert_eq!(ids(&r["media"]), [m[0].clone()], "{chemin}");
        assert_eq!(r["media"][0]["place"], "Lisbonne, Portugal");
    }
    assert_eq!(
        e.get("alice", "/media?zone=38,-10").await.statut,
        StatusCode::BAD_REQUEST
    );

    let r = e
        .envoyer(
            "alice",
            "POST",
            &format!("/media/{}/stream", m[0]),
            &json!({}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK);
    let chemin = r.json()["path"].as_str().unwrap().to_string();
    sqlx::query("UPDATE medias SET video_directe = true WHERE id::text = $1")
        .bind(&m[0])
        .execute(e.state.pool())
        .await
        .unwrap();
    let r = e.appel(None, "GET", &chemin).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(r.corps.len(), 120);
    let faux = chemin.replace(&m[0], &m[1]);
    assert_eq!(
        e.appel(None, "GET", &faux).await.statut,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        e.envoyer(
            "bruno",
            "POST",
            &format!("/media/{}/stream", m[0]),
            &json!({})
        )
        .await
        .statut,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn reponses_distinguees_par_origine_dans_le_cache() {
    let Some(e) = env().await else { return };
    let sans = e.get("alice", "/me").await;
    assert_eq!(sans.entetes["vary"], "Origin");
    assert!(!sans.entetes.contains_key("access-control-allow-origin"));
    let origine = "https://estompe.plbls.fr";
    let avec = e.avec_entete("alice", "/me", "origin", origine).await;
    assert_eq!(avec.entetes["access-control-allow-origin"], origine);
    assert_eq!(avec.entetes.get_all("vary").iter().count(), 1);
}

async fn album_neuf(e: &Env) {
    let r = e
        .envoyer(
            "alice",
            "POST",
            "/albums",
            &json!({"id": N1, "name": "Vacances"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED);
}

async fn partager(e: &Env, qui: &str, corps: Value) -> crate::testutil::Rep {
    let mut v = json!({"role": "read"});
    v.as_object_mut()
        .unwrap()
        .extend(corps.as_object().unwrap().clone());
    e.envoyer(qui, "POST", &format!("/albums/{N1}/shares"), &v)
        .await
}

#[tokio::test]
async fn partage_avec_un_compte() {
    let Some(e) = env().await else { return };
    album_neuf(&e).await;
    let r = partager(
        &e,
        "alice",
        json!({"account": "sub-bruno", "name": "Bruno"}),
    )
    .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    assert_eq!(r.json()["account"], "sub-bruno");
    assert_eq!(r.json()["name"], "Bruno");
    assert!(
        !r.texte().contains("bruno@x.fr"),
        "une adresse que le propriétaire n'a pas donnée ne se lit pas"
    );
    let donnes = e.get("alice", "/albums").await;
    assert!(!donnes.texte().contains("bruno@x.fr"));
    assert_eq!(
        donnes.json()[0]["shared_with"],
        json!([{"account": "sub-bruno", "name": "Bruno"}])
    );
    let recus = e.get("bruno", "/albums").await.json();
    assert_eq!(recus[0]["owner"], "sub-alice");
    assert_eq!(recus[0]["owner_name"], "alice");
    assert_eq!(recus[0]["shared_with"], json!([]));
    assert_eq!(
        e.get("bruno", &format!("/albums/{N1}")).await.statut,
        StatusCode::OK
    );
    assert_eq!(
        e.get("chloe", &format!("/albums/{N1}")).await.statut,
        StatusCode::NOT_FOUND
    );
    assert_eq!(e.get("chloe", "/albums").await.json(), json!([]));
    assert_eq!(
        partager(&e, "bruno", json!({"account": "sub-chloe"}))
            .await
            .statut,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        partager(&e, "chloe", json!({"account": "sub-bruno"}))
            .await
            .statut,
        StatusCode::NOT_FOUND
    );
    let r = partager(&e, "alice", json!({"email": "bruno@x.fr", "role": "add"})).await;
    assert_eq!(
        r.statut,
        StatusCode::CREATED,
        "même personne : un seul partage"
    );
    assert_eq!(r.json()["role"], "add");
    assert_eq!(r.json()["name"], "Bruno");
    let id = r.json()["id"].as_str().unwrap().to_string();
    let chemin = format!("/albums/{N1}/shares/{id}");
    assert_eq!(
        e.appel(Some("chloe"), "DELETE", &chemin).await.statut,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        e.appel(Some("bruno"), "DELETE", &chemin).await.statut,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        e.get("bruno", &format!("/albums/{N1}")).await.statut,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn partage_refuse_sans_compte_ni_acces() {
    let Some(e) = env().await else { return };
    album_neuf(&e).await;
    for (corps, statut, code) in [
        (json!({}), StatusCode::BAD_REQUEST, "invalid"),
        (
            json!({"account": "sub-bruno", "email": "bruno@x.fr"}),
            StatusCode::BAD_REQUEST,
            "invalid",
        ),
        (
            json!({"email": "bruno"}),
            StatusCode::BAD_REQUEST,
            "invalid",
        ),
        (
            json!({"account": "sub-alice"}),
            StatusCode::BAD_REQUEST,
            "invalid",
        ),
        (
            json!({"account": "sub-bruno", "name": "x".repeat(101)}),
            StatusCode::BAD_REQUEST,
            "invalid",
        ),
        (
            json!({"account": "sub-inconnu"}),
            StatusCode::NOT_FOUND,
            "unknown_account",
        ),
        (
            json!({"account": "sub-personne"}),
            StatusCode::CONFLICT,
            "no_access",
        ),
    ] {
        let r = partager(&e, "alice", corps.clone()).await;
        assert_eq!(r.statut, statut, "{corps} : {}", r.texte());
        assert_eq!(r.json()["error"], code, "{corps}");
    }
    let sans_acces = partager(&e, "alice", json!({"email": "personne@x.fr"})).await;
    let inconnue = partager(&e, "alice", json!({"email": "zoe@x.fr"})).await;
    assert_eq!(inconnue.statut, StatusCode::NOT_FOUND);
    assert_eq!(
        (sans_acces.statut, sans_acces.texte()),
        (inconnue.statut, inconnue.texte()),
        "un compte sans accès ne se distingue pas d'une adresse inconnue"
    );
    for _ in 0..8 {
        partager(&e, "alice", json!({"email": "zoe@x.fr"})).await;
    }
    assert_eq!(
        partager(&e, "alice", json!({"email": "bruno@x.fr"}))
            .await
            .statut,
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(
        e.get("alice", "/albums").await.json()[0]["shared_with"],
        json!([])
    );
    e.droits.lock().unwrap().insert("panne".into(), vec![]);
    assert_eq!(
        partager(&e, "alice", json!({"account": "sub-bruno"}))
            .await
            .statut,
        StatusCode::SERVICE_UNAVAILABLE
    );
}

#[tokio::test]
async fn ancien_partage_par_adresse_rattache_au_compte() {
    let Some(e) = env().await else { return };
    album_neuf(&e).await;
    sqlx::query(
        "INSERT INTO album_partages (id, album_id, email, role)
         VALUES (gen_random_uuid(), $1::uuid, 'bruno@x.fr', 'read')",
    )
    .bind(N1)
    .execute(e.state.pool())
    .await
    .unwrap();
    let chemin = format!("/albums/{N1}");
    assert_eq!(e.get("bruno", &chemin).await.statut, StatusCode::OK);
    assert_eq!(
        e.get("alice", "/albums").await.json()[0]["shared_with"],
        json!([{"account": "sub-bruno", "name": "bruno@x.fr"}])
    );
    assert_eq!(e.get("bruno", &chemin).await.statut, StatusCode::OK);
    sqlx::query("UPDATE album_partages SET compte = 'sub-chloe'")
        .execute(e.state.pool())
        .await
        .unwrap();
    assert_eq!(
        e.get("bruno", &chemin).await.statut,
        StatusCode::NOT_FOUND,
        "une adresse reprise par un autre compte n'ouvre plus le partage"
    );
    assert_eq!(e.get("chloe", &chemin).await.statut, StatusCode::OK);
}
