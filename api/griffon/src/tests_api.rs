use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::{
    garde::Garde,
    routes,
    testutil::{Env, appel_sur, env},
};

const N1: &str = "00000000-0000-4000-8000-000000000001";
const N2: &str = "00000000-0000-4000-8000-000000000002";
const N3: &str = "00000000-0000-4000-8000-000000000003";
const D1: &str = "00000000-0000-4000-8000-0000000000d1";
const D2: &str = "00000000-0000-4000-8000-0000000000d2";
const D3: &str = "00000000-0000-4000-8000-0000000000d3";

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

async fn note(
    e: &Env,
    qui: &str,
    id: &str,
    dossier: Option<&str>,
    titre: &str,
    contenu: &str,
) -> Value {
    let r = e
        .envoyer(
            qui,
            "POST",
            "/notes",
            &json!({"id": id, "folder_id": dossier, "title": titre, "content": contenu}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    r.json()
}

async fn dossier(e: &Env, qui: &str, id: &str, parent: Option<&str>, nom: &str) -> Value {
    let r = e
        .envoyer(
            qui,
            "POST",
            "/folders",
            &json!({"id": id, "parent_id": parent, "name": nom}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    r.json()
}

async fn ecrire(e: &Env, qui: &str, id: &str, corps: Value) -> crate::testutil::Rep {
    e.envoyer(qui, "PUT", &format!("/notes/{id}"), &corps).await
}

fn ids(v: &Value) -> Vec<String> {
    let mut l: Vec<String> = v
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect();
    l.sort();
    l
}

fn ids_de(v: &Value) -> Vec<String> {
    let mut l: Vec<String> = v
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["id"].as_str().unwrap().to_string())
        .collect();
    l.sort();
    l
}

#[tokio::test]
async fn chaque_route_protegee_refuse_sans_session_et_sans_permission() {
    let Some(e) = env().await else { return };
    let mut protegees = 0;
    for (route, _) in routes::table(0) {
        let chemin = route.chemin.replace("{id}", N1);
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
    assert!(protegees >= 15);
}

#[tokio::test]
async fn note_creee_lue_modifiee_avec_tags_et_liens() {
    let Some(e) = env().await else { return };
    let n = note(
        &e,
        "alice",
        N1,
        None,
        "  ",
        "Idée #Projet, voir [[Courses|liste]]\n```\n#code\n```",
    )
    .await;
    assert_eq!(n["title"], "");
    assert_eq!(n["tags"], json!(["projet"]));
    assert_eq!(n["links"], json!(["courses"]));
    assert_eq!(n["version"], 1);
    assert_eq!(n["role"], "owner");
    let encore = e
        .envoyer(
            "alice",
            "POST",
            "/notes",
            &json!({"id": N1, "title": "autre", "content": ""}),
        )
        .await;
    assert_eq!(
        encore.statut,
        StatusCode::OK,
        "création rejouée : même note"
    );
    assert_eq!(encore.json()["title"], "");
    let r = e
        .envoyer(
            "bruno",
            "POST",
            "/notes",
            &json!({"id": N1, "title": "x", "content": ""}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CONFLICT);
    assert_eq!(
        e.get("bruno", &format!("/notes/{N1}")).await.statut,
        StatusCode::NOT_FOUND
    );
    let r = ecrire(
        &e,
        "alice",
        N1,
        json!({"title": "Idées", "content": "#autre", "folder_id": null, "version": 1}),
    )
    .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let n = r.json();
    assert_eq!(
        (n["version"].clone(), n["tags"].clone(), n["links"].clone()),
        (json!(2), json!(["autre"]), json!([]))
    );
    assert_eq!(
        e.get("alice", &format!("/notes/{N1}")).await.json()["title"],
        "Idées"
    );
    let r = e
        .envoyer(
            "alice",
            "POST",
            "/notes",
            &json!({"id": "pas-un-uuid", "title": "x"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    let r = e
        .envoyer(
            "alice",
            "POST",
            "/notes",
            &json!({"id": N2, "title": "x", "content": "a".repeat(1_000_001)}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn version_perimee_donne_une_copie_de_conflit_sans_rien_perdre() {
    let Some(e) = env().await else { return };
    dossier(&e, "alice", D1, None, "Perso").await;
    note(&e, "alice", N1, Some(D1), "Courses", "pain").await;
    let r = ecrire(
        &e,
        "alice",
        N1,
        json!({"title": "Courses", "content": "pain, lait", "folder_id": D1, "version": 1}),
    )
    .await;
    assert_eq!(r.statut, StatusCode::OK);
    let r = ecrire(
        &e,
        "alice",
        N1,
        json!({"title": "Courses", "content": "pain, œufs", "folder_id": D1, "version": 1, "device": "Pixel"}),
    )
    .await;
    assert_eq!(r.statut, StatusCode::CONFLICT, "{}", r.texte());
    let v = r.json();
    assert_eq!(v["note"]["content"], "pain, lait");
    assert_eq!(v["copy"]["content"], "pain, œufs");
    assert_eq!(v["copy"]["folder_id"], D1);
    assert!(
        v["copy"]["title"]
            .as_str()
            .unwrap()
            .starts_with("Courses (conflit Pixel, ")
    );
    let s = e.get("alice", "/sync").await.json();
    assert_eq!(s["notes"].as_array().unwrap().len(), 2);
    assert_eq!(
        e.get("alice", &format!("/notes/{N1}")).await.json()["version"],
        2
    );
    let r = ecrire(
        &e,
        "alice",
        N1,
        json!({"title": "Courses", "content": "pain, riz", "folder_id": D1, "version": 1, "merge": true}),
    )
    .await;
    assert_eq!(r.statut, StatusCode::CONFLICT, "{}", r.texte());
    assert_eq!(r.json()["note"]["content"], "pain, lait");
    assert_eq!(r.json().get("copy"), None);
    let s = e.get("alice", "/sync").await.json();
    assert_eq!(s["notes"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn synchro_incrementale_et_liste_des_visibles() {
    let Some(e) = env().await else { return };
    dossier(&e, "alice", D1, None, "A").await;
    note(&e, "alice", N1, Some(D1), "un", "").await;
    let s = e.get("alice", "/sync?since=0").await.json();
    let curseur = s["cursor"].as_i64().unwrap();
    assert_eq!(ids_de(&s["notes"]), [N1]);
    assert_eq!(ids_de(&s["folders"]), [D1]);
    let vide = e
        .get("alice", &format!("/sync?since={curseur}"))
        .await
        .json();
    assert_eq!(vide["notes"], json!([]));
    assert_eq!(vide["cursor"], curseur);
    note(&e, "alice", N2, None, "deux", "").await;
    assert_eq!(
        e.envoyer("alice", "DELETE", &format!("/notes/{N1}"), &json!({}))
            .await
            .statut,
        StatusCode::NO_CONTENT
    );
    let s = e
        .get("alice", &format!("/sync?since={curseur}"))
        .await
        .json();
    assert_eq!(ids_de(&s["notes"]), [N1, N2]);
    let supprimee = s["notes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == N1)
        .unwrap();
    assert!(supprimee["deleted_at"].is_string());
    assert!(s["cursor"].as_i64().unwrap() > curseur);
    assert_eq!(ids(&s["visible"]["notes"]), [N1, N2]);
    assert_eq!(
        e.get("bruno", "/sync").await.json()["visible"]["notes"],
        json!([])
    );
}

#[tokio::test]
async fn dossiers_imbriques_deplacement_sans_boucle() {
    let Some(e) = env().await else { return };
    dossier(&e, "alice", D1, None, "Racine").await;
    dossier(&e, "alice", D2, Some(D1), "Sous").await;
    dossier(&e, "alice", D3, Some(D2), "Sous-sous").await;
    let r = e
        .envoyer(
            "alice",
            "PATCH",
            &format!("/folders/{D1}"),
            &json!({"parent_id": D3}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST, "{}", r.texte());
    let r = e
        .envoyer(
            "alice",
            "PATCH",
            &format!("/folders/{D1}"),
            &json!({"parent_id": D1}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    let r = e
        .envoyer(
            "alice",
            "PATCH",
            &format!("/folders/{D3}"),
            &json!({"parent_id": null, "name": "Libre"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK);
    assert_eq!(
        (r.json()["parent_id"].clone(), r.json()["name"].clone()),
        (Value::Null, json!("Libre"))
    );
    let r = e
        .envoyer(
            "alice",
            "PATCH",
            &format!("/folders/{D2}"),
            &json!({"name": "Renommé"}),
        )
        .await;
    assert_eq!(r.json()["parent_id"], D1);
    let r = e
        .envoyer(
            "bruno",
            "POST",
            "/folders",
            &json!({"id": N3, "parent_id": D1, "name": "intrus"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
    let r = e
        .envoyer("alice", "POST", "/folders", &json!({"id": N3, "name": " "}))
        .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn corbeille_restauration_et_purge() {
    let Some(e) = env().await else { return };
    dossier(&e, "alice", D1, None, "Projet").await;
    dossier(&e, "alice", D2, Some(D1), "Sous").await;
    note(&e, "alice", N1, Some(D2), "dedans", "").await;
    note(&e, "alice", N2, None, "seule", "").await;
    assert_eq!(
        e.envoyer("alice", "DELETE", &format!("/folders/{D1}"), &json!({}))
            .await
            .statut,
        StatusCode::NO_CONTENT
    );
    let n = e.get("alice", &format!("/notes/{N1}")).await.json();
    assert!(n["deleted_at"].is_string(), "la note suit son dossier");
    let r = ecrire(
        &e,
        "alice",
        N1,
        json!({"title": "dedans", "content": "x", "folder_id": D2, "version": 1}),
    )
    .await;
    assert_eq!(
        r.statut,
        StatusCode::CONFLICT,
        "écrire une note supprimée crée une copie"
    );
    let copie = r.json()["copy"].clone();
    assert_eq!(copie["folder_id"], Value::Null);
    assert!(copie["deleted_at"].is_null());
    let r = e
        .envoyer(
            "alice",
            "POST",
            &format!("/folders/{D1}/restore"),
            &json!({}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK);
    assert!(e.get("alice", &format!("/notes/{N1}")).await.json()["deleted_at"].is_null());
    e.envoyer("alice", "DELETE", &format!("/folders/{D2}"), &json!({}))
        .await;
    let r = e
        .envoyer("alice", "POST", &format!("/notes/{N1}/restore"), &json!({}))
        .await;
    assert_eq!(
        r.json()["folder_id"],
        Value::Null,
        "dossier encore à la corbeille : note à la racine"
    );
    e.envoyer("alice", "DELETE", &format!("/notes/{N2}"), &json!({}))
        .await;
    sqlx::query("UPDATE notes SET supprime_le = now() - interval '31 days' WHERE id = $1::uuid")
        .bind(N2)
        .execute(e.state.pool())
        .await
        .unwrap();
    assert_eq!(crate::corbeille::purger(&e.state).await.unwrap(), 1);
    assert_eq!(
        e.get("alice", &format!("/notes/{N2}")).await.statut,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        e.envoyer("alice", "DELETE", "/trash", &json!({}))
            .await
            .statut,
        StatusCode::NO_CONTENT
    );
    let s = e.get("alice", "/sync").await.json();
    assert_eq!(ids(&s["visible"]["folders"]), [D1]);
    assert_eq!(ids(&s["visible"]["notes"]).len(), 2);
}

#[tokio::test]
async fn partage_de_dossier_en_lecture_puis_ecriture() {
    let Some(e) = env().await else { return };
    dossier(&e, "alice", D1, None, "Commun").await;
    dossier(&e, "alice", D2, Some(D1), "Sous").await;
    note(&e, "alice", N1, Some(D2), "partagée", "#tag").await;
    note(&e, "alice", N2, None, "privée", "").await;
    let r = e
        .envoyer(
            "alice",
            "POST",
            "/shares",
            &json!({"kind": "folder", "target_id": D1, "email": "Bruno@X.fr", "role": "read"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    let partage = r.json()["id"].as_str().unwrap().to_string();
    let s = e.get("bruno", "/sync").await.json();
    assert_eq!(ids(&s["visible"]["notes"]), [N1]);
    assert_eq!(ids(&s["visible"]["folders"]), [D1, D2]);
    assert_eq!(s["notes"][0]["role"], "read");
    let r = ecrire(
        &e,
        "bruno",
        N1,
        json!({"title": "x", "content": "y", "folder_id": D2, "version": 1}),
    )
    .await;
    assert_eq!(r.statut, StatusCode::FORBIDDEN);
    let recus = e.get("bruno", "/shares").await.json();
    assert_eq!(recus["received"][0]["owner_name"], "alice");
    assert_eq!(recus["received"][0]["kind"], "folder");
    let r = e
        .envoyer(
            "bruno",
            "POST",
            "/shares",
            &json!({"kind": "folder", "target_id": D1, "email": "chloe@x.fr", "role": "read"}),
        )
        .await;
    assert_eq!(
        r.statut,
        StatusCode::FORBIDDEN,
        "seul le propriétaire partage"
    );
    let r = e
        .envoyer(
            "alice",
            "POST",
            "/shares",
            &json!({"kind": "folder", "target_id": D1, "email": "bruno@x.fr", "role": "write"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK, "changement de rôle");
    let r = ecrire(
        &e,
        "bruno",
        N1,
        json!({"title": "partagée", "content": "modifié", "folder_id": D2, "version": 1}),
    )
    .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(r.json()["updated_by"], "sub-bruno");
    let n = note(&e, "bruno", N3, Some(D2), "de bruno", "").await;
    assert_eq!(n["role"], "write");
    assert_eq!(
        e.get("alice", &format!("/notes/{N3}")).await.json()["role"],
        "owner",
        "la note appartient au dossier"
    );
    let r = ecrire(
        &e,
        "bruno",
        N3,
        json!({"title": "de bruno", "content": "", "folder_id": null, "version": 1}),
    )
    .await;
    assert_eq!(
        r.statut,
        StatusCode::FORBIDDEN,
        "sortir du partage : réservé au propriétaire"
    );
    let r = e
        .envoyer("bruno", "POST", &format!("/notes/{N1}/restore"), &json!({}))
        .await;
    assert_eq!(r.statut, StatusCode::FORBIDDEN);
    assert_eq!(
        e.get("chloe", &format!("/notes/{N1}")).await.statut,
        StatusCode::NOT_FOUND
    );
    let r = e
        .envoyer("bruno", "DELETE", &format!("/shares/{partage}"), &json!({}))
        .await;
    assert_eq!(
        r.statut,
        StatusCode::NO_CONTENT,
        "le destinataire peut quitter le partage"
    );
    assert_eq!(
        e.get("bruno", "/sync").await.json()["visible"]["notes"],
        json!([])
    );
}

#[tokio::test]
async fn partage_de_note_seule_et_corbeille_masquee() {
    let Some(e) = env().await else { return };
    dossier(&e, "alice", D1, None, "Privé").await;
    note(&e, "alice", N1, Some(D1), "une", "").await;
    let r = e
        .envoyer(
            "alice",
            "POST",
            "/shares",
            &json!({"kind": "note", "target_id": N1, "email": "bruno@x.fr", "role": "write"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED);
    let s = e.get("bruno", "/sync").await.json();
    assert_eq!(ids(&s["visible"]["notes"]), [N1]);
    assert_eq!(s["visible"]["folders"], json!([]));
    let r = e
        .envoyer(
            "alice",
            "POST",
            "/shares",
            &json!({"kind": "note", "target_id": N1, "email": "alice@x.fr", "role": "read"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    e.envoyer("alice", "DELETE", &format!("/notes/{N1}"), &json!({}))
        .await;
    assert_eq!(
        e.get("bruno", "/sync").await.json()["visible"]["notes"],
        json!([])
    );
    assert_eq!(
        e.get("bruno", "/shares").await.json()["received"],
        json!([])
    );
}

#[tokio::test]
async fn recherche_plein_texte_et_par_tag() {
    let Some(e) = env().await else { return };
    note(
        &e,
        "alice",
        N1,
        None,
        "Recettes",
        "Les crêpes demandent du lait et des œufs. #cuisine",
    )
    .await;
    note(
        &e,
        "alice",
        N2,
        None,
        "Voyage",
        "Prévoir un adaptateur. #vacances",
    )
    .await;
    note(&e, "bruno", N3, None, "Recettes de bruno", "crêpes").await;
    let r = e.get("alice", "/search?q=cr%C3%AApe").await.json();
    let res = r["results"].as_array().unwrap();
    assert_eq!(res.len(), 1, "{r}");
    assert_eq!(res[0]["id"], N1);
    assert!(res[0]["snippet"].as_str().unwrap().contains("\u{e000}"));
    let r = e.get("alice", "/search?q=voy").await.json();
    assert_eq!(r["results"][0]["id"], N2, "titre partiel");
    let r = e.get("alice", "/search?tag=%23Cuisine").await.json();
    assert_eq!(ids_de(&r["results"]), [N1]);
    assert_eq!(
        e.get("alice", "/search?q=").await.json()["results"],
        json!([])
    );
    let r = e.get("alice", "/search?q=100%25").await;
    assert_eq!(r.statut, StatusCode::OK);
}

#[tokio::test]
async fn fichiers_envoyes_lus_et_effaces_avec_la_note() {
    let Some(e) = env().await else { return };
    note(&e, "alice", N1, None, "Photo", "").await;
    let r = e
        .brut(
            "alice",
            &format!("/notes/{N1}/files?name=plan.png"),
            "image/png",
            PNG.to_vec(),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte());
    let id = r.json()["id"].as_str().unwrap().to_string();
    assert_eq!(r.json()["type"], "image/png");
    let r = e.get("alice", &format!("/files/{id}")).await;
    assert_eq!(r.statut, StatusCode::OK);
    assert_eq!(r.corps, PNG);
    assert_eq!(r.entetes["content-type"], "image/png");
    assert!(
        r.entetes["content-security-policy"]
            .to_str()
            .unwrap()
            .contains("sandbox")
    );
    assert_eq!(
        e.get("bruno", &format!("/files/{id}")).await.statut,
        StatusCode::NOT_FOUND
    );
    let r = e
        .brut(
            "alice",
            &format!("/notes/{N1}/files"),
            "image/png",
            b"<svg>".to_vec(),
        )
        .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    let r = e
        .brut(
            "alice",
            &format!("/notes/{N1}/files"),
            "image/svg+xml",
            b"<svg>".to_vec(),
        )
        .await;
    assert_eq!(r.statut, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    let r = e
        .brut(
            "bruno",
            &format!("/notes/{N1}/files"),
            "image/png",
            PNG.to_vec(),
        )
        .await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
    let sur_disque = std::fs::read(e.dossier.path().join(&id)).unwrap();
    assert!(
        !sur_disque.windows(4).any(|w| w == &PNG[..4]),
        "fichier chiffré sur le disque"
    );
    e.envoyer("alice", "DELETE", &format!("/notes/{N1}"), &json!({}))
        .await;
    e.envoyer("alice", "DELETE", "/trash", &json!({})).await;
    assert!(
        !e.dossier.path().join(&id).exists(),
        "fichier effacé du disque avec la note"
    );
}

#[tokio::test]
async fn origine_refusee_pour_une_ecriture_par_cookie() {
    let Some(e) = env().await else { return };
    let req = axum::http::Request::builder()
        .method("POST")
        .uri("/notes")
        .header("cookie", "__Secure-plbls_sid=alice")
        .header("origin", "https://pirate.example")
        .header("content-type", "application/json")
        .body(axum::body::Body::from(
            json!({"id": N1, "title": "x"}).to_string(),
        ))
        .unwrap();
    let r = crate::testutil::requete(&e.app, req).await;
    assert_eq!(r.statut, StatusCode::FORBIDDEN);
}

async fn partager(e: &Env, qui: &str, corps: Value) -> crate::testutil::Rep {
    let mut v = json!({"kind": "note", "target_id": N1, "role": "read"});
    v.as_object_mut()
        .unwrap()
        .extend(corps.as_object().unwrap().clone());
    e.envoyer(qui, "POST", "/shares", &v).await
}

#[tokio::test]
async fn partage_avec_un_compte() {
    let Some(e) = env().await else { return };
    note(&e, "alice", N1, None, "une", "").await;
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
    let donnes = e.get("alice", "/shares").await;
    assert!(!donnes.texte().contains("bruno@x.fr"));
    let recus = e.get("bruno", "/shares").await.json();
    assert_eq!(recus["received"][0]["owner"], "sub-alice");
    assert_eq!(
        e.get("bruno", &format!("/notes/{N1}")).await.statut,
        StatusCode::OK
    );
    assert_eq!(
        e.get("chloe", &format!("/notes/{N1}")).await.statut,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        e.get("chloe", "/shares").await.json()["received"],
        json!([])
    );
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
    let r = partager(&e, "alice", json!({"email": "bruno@x.fr", "role": "write"})).await;
    assert_eq!(r.statut, StatusCode::OK, "même personne : un seul partage");
    assert_eq!(r.json()["role"], "write");
    assert_eq!(r.json()["name"], "Bruno");
    let id = r.json()["id"].as_str().unwrap().to_string();
    let chemin = format!("/shares/{id}");
    assert_eq!(
        e.envoyer("chloe", "DELETE", &chemin, &json!({}))
            .await
            .statut,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        e.envoyer("bruno", "DELETE", &chemin, &json!({}))
            .await
            .statut,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        e.get("bruno", &format!("/notes/{N1}")).await.statut,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn partage_refuse_sans_compte_ni_acces() {
    let Some(e) = env().await else { return };
    note(&e, "alice", N1, None, "une", "").await;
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
    assert_eq!(e.get("alice", "/shares").await.json()["given"], json!([]));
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
    note(&e, "alice", N1, None, "une", "").await;
    sqlx::query(
        "INSERT INTO partages (proprietaire, proprietaire_nom, note_id, email, role)
         VALUES ('sub-alice', 'alice', $1::uuid, 'bruno@x.fr', 'read')",
    )
    .bind(N1)
    .execute(e.state.pool())
    .await
    .unwrap();
    let chemin = format!("/notes/{N1}");
    assert_eq!(e.get("bruno", &chemin).await.statut, StatusCode::OK);
    let donnes = e.get("alice", "/shares").await.json();
    assert_eq!(donnes["given"][0]["account"], "sub-bruno");
    assert_eq!(donnes["given"][0]["email"], "bruno@x.fr");
    assert_eq!(e.get("bruno", &chemin).await.statut, StatusCode::OK);
    sqlx::query("UPDATE partages SET compte = 'sub-chloe'")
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
