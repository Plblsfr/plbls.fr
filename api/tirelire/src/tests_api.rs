use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::{
    categories::CATEGORIES,
    garde::Garde,
    import, routes,
    testutil::{Env, PASSAGE_ANNEE, TOTAL_FAUX, TROIS_PAGES, appel_sur, env, pages, pdf},
};

fn trois_pages() -> Vec<u8> {
    pdf(&pages(TROIS_PAGES), "a")
}

fn passage_annee() -> Vec<u8> {
    pdf(&pages(PASSAGE_ANNEE), "a")
}

fn nombre(v: &Value, cle: &str) -> usize {
    v[cle].as_array().map_or(usize::MAX, Vec::len)
}

async fn compter(e: &Env, sql: &str, sub: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string()))
        .bind(sub)
        .fetch_one(e.state.pool())
        .await
        .unwrap()
}

async fn operations(e: &Env, sub: &str) -> i64 {
    compter(e, "SELECT count(*) FROM operations WHERE sub = $1", sub).await
}

async fn id_par_libelle(e: &Env, sub: &str, libelle: &str) -> i64 {
    sqlx::query_scalar("SELECT id FROM operations WHERE sub = $1 AND libelle = $2")
        .bind(sub)
        .bind(libelle)
        .fetch_one(e.state.pool())
        .await
        .unwrap()
}

#[tokio::test]
async fn chaque_route_protegee_refuse_sans_session_et_sans_permission() {
    let Some(e) = env().await else { return };
    let mut protegees = 0;
    for (route, _) in routes::table(0) {
        let chemin = route.chemin.replace("{id}", "1");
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
                for qui in [None, Some("invalide")] {
                    assert_eq!(
                        appel(qui).await.statut,
                        StatusCode::UNAUTHORIZED,
                        "{m} {chemin} pour {qui:?}"
                    );
                }
                assert_eq!(appel(Some("personne")).await.statut, StatusCode::OK);
            }
            Garde::Public(_) => {
                let statut = appel(None).await.statut;
                assert_ne!(statut, StatusCode::UNAUTHORIZED, "{m} {chemin}");
                assert_ne!(statut, StatusCode::FORBIDDEN, "{m} {chemin}");
            }
        }
    }
    assert!(protegees >= 6, "{protegees}");
}

#[tokio::test]
async fn moi_annonce_la_permission() {
    let Some(e) = env().await else { return };
    assert_eq!(
        e.get("alice", "/me").await.json(),
        json!({"sub": "sub-alice", "name": "alice", "email": "alice@x.fr", "permissions": {"access": true, "bank": true}, "limits": {"file_bytes": 8 << 20, "upload_bytes": 32 << 20, "files": 24}})
    );
    assert_eq!(
        e.get("personne", "/me").await.json()["permissions"]["access"],
        false
    );
}

#[tokio::test]
async fn import_de_plusieurs_fichiers_traites_independamment() {
    let Some(e) = env().await else { return };
    let r = e
        .importer(
            "alice",
            &[
                ("mars.pdf", &trois_pages()),
                ("faux.pdf", &pdf(&pages(TOTAL_FAUX), "a")),
                ("notes.txt", b"bonjour"),
                ("janvier.pdf", &passage_annee()),
            ],
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    let resultats = r.json()["results"].clone();
    let vus: Vec<(&str, &str)> = resultats
        .as_array()
        .unwrap()
        .iter()
        .map(|x| (x["file"].as_str().unwrap(), x["status"].as_str().unwrap()))
        .collect();
    assert_eq!(
        vus,
        [
            ("mars.pdf", "imported"),
            ("faux.pdf", "rejected"),
            ("notes.txt", "rejected"),
            ("janvier.pdf", "imported")
        ]
    );
    let mars = &resultats[0]["statement"];
    assert_eq!(
        (
            &mars["number"],
            &mars["year"],
            &mars["from"],
            &mars["to"],
            &mars["operations"],
            &mars["pages"]
        ),
        (
            &json!(3),
            &json!(2025),
            &json!("2025-02-07"),
            &json!("2025-03-07"),
            &json!(15),
            &json!(3)
        )
    );
    assert_eq!(
        (
            &mars["old_balance"],
            &mars["total_debits"],
            &mars["total_credits"],
            &mars["new_balance"]
        ),
        (
            &json!(120_436),
            &json!(89_133),
            &json!(192_839),
            &json!(224_142)
        )
    );
    assert_eq!(
        mars["checks"],
        json!({
            "total_debits": {"expected": 89_133, "read": 89_133},
            "total_credits": {"expected": 192_839, "read": 192_839},
            "new_balance": {"expected": 224_142, "read": 224_142},
            "operations": 15,
            "unrecognized_lines": 0,
        })
    );
    assert_eq!(mars["sha256"], import::empreinte(&trois_pages()));
    let faux = &resultats[1]["error"];
    assert_eq!(faux["code"], "checks_failed");
    assert_eq!(
        faux["gaps"],
        json!([{"check": "total_debits", "expected": 99_999, "read": 89_133}])
    );
    assert_eq!(nombre(faux, "unrecognized_lines"), 2);
    assert_eq!(faux["unrecognized_lines"][1]["page"], 1);
    assert_eq!(resultats[2]["error"]["code"], "not_a_pdf");
    assert_eq!(resultats[3]["statement"]["old_balance"], -12_000);

    let releves = e.get("alice", "/statements").await.json();
    let numeros: Vec<(i64, i64)> = releves["statements"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| (x["year"].as_i64().unwrap(), x["number"].as_i64().unwrap()))
        .collect();
    assert_eq!(numeros, [(2026, 1), (2025, 3)]);
    let comptes = e.get("alice", "/accounts").await.json();
    assert_eq!(nombre(&comptes, "accounts"), 1);
    let compte = &comptes["accounts"][0];
    assert_eq!(
        (
            &compte["bank"],
            &compte["iban"],
            &compte["bic"],
            &compte["holder"],
            &compte["statements"]
        ),
        (
            &json!("cmb"),
            &json!("FR7612345678900123456789034"),
            &json!("FICTFRPPXXX"),
            &json!("MME LEGRAND CAMILLE"),
            &json!(2)
        )
    );
    assert_eq!(operations(&e, "sub-alice").await, 20);
    assert_eq!(r.json()["questions"], 16);
    let personne: (String, Option<i32>) =
        sqlx::query_as("SELECT periode, jour_debut FROM personnes WHERE sub = 'sub-alice'")
            .fetch_one(e.state.pool())
            .await
            .unwrap();
    assert_eq!(personne, ("calendaire".to_string(), None));
    let sans_commercant = compter(
        &e,
        "SELECT count(*) FROM operations WHERE sub = $1 AND commercant_id IS NULL",
        "sub-alice",
    )
    .await;
    assert_eq!(sans_commercant, 0);
    let commercants = compter(
        &e,
        "SELECT count(*) FROM commercants WHERE sub = $1",
        "sub-alice",
    )
    .await;
    assert!(commercants > 0 && commercants <= 20, "{commercants}");
}

#[tokio::test]
async fn detail_d_une_operation() {
    let Some(e) = env().await else { return };
    let r = e
        .importer("alice", &[("a.pdf", &trois_pages())])
        .await
        .json();
    let mars = r["results"][0]["statement"]["id"].as_i64().unwrap();
    let id = id_par_libelle(
        &e,
        "sub-alice",
        "CARTE 20/02 Jeux En Ligne Fictifs Fictiville",
    )
    .await;
    let o = e.get("alice", &format!("/operations/{id}")).await.json()["operation"].clone();
    assert_eq!(
        o,
        json!({
            "id": id,
            "statement_id": mars,
            "account_id": r["results"][0]["statement"]["account_id"],
            "date": "2025-02-20",
            "value_date": "2025-02-20",
            "purchase_date": "2025-02-20",
            "counted_date": "2025-02-20",
            "section": "PAIEMENTS PAR CARTE",
            "type": "carte",
            "label": "CARTE 20/02 Jeux En Ligne Fictifs Fictiville",
            "details": [],
            "merchant": "Jeux En Ligne Fictifs Fictiville",
            "amount": 1599,
            "direction": "credit",
            "merchant_id": o["merchant_id"],
            "merchant_name": "Jeux En Ligne Fictifs Fictiville",
            "merchant_ambiguous": false,
            "merchant_category": null,
            "category": null,
            "category_source": null,
        })
    );
    assert!(o["merchant_id"].is_i64());
    let id = id_par_libelle(&e, "sub-alice", "PRLV SEPA TELECOM IMAGINAIRE SA").await;
    let o = e.get("alice", &format!("/operations/{id}")).await.json()["operation"].clone();
    assert_eq!(nombre(&o, "details"), 4);
    assert_eq!(o["merchant"], Value::Null);
    assert_eq!(o["merchant_name"], "Telecom Imaginaire");
    assert_eq!(o["purchase_date"], Value::Null);
    assert_eq!(o["counted_date"], o["date"]);
    for faux in ["abc", "0", "-1", "999999999"] {
        let r = e.get("alice", &format!("/operations/{faux}")).await;
        assert_eq!(r.statut, StatusCode::NOT_FOUND, "{faux}");
    }
    assert_eq!(
        e.get("bruno", &format!("/operations/{id}")).await.statut,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn cherche_une_operation_par_morceau_de_mot() {
    let Some(e) = env().await else { return };
    e.importer("alice", &[("a.pdf", &trois_pages())]).await;
    let id = id_par_libelle(&e, "sub-alice", "PRLV SEPA TELECOM IMAGINAIRE SA").await;
    for q in ["télécom", "imagin%20TELE", "%C2%AB%20Telecom%20%C2%BB"] {
        let r = e.get("alice", &format!("/operations?q={q}")).await.json();
        let ids: Vec<i64> = r["operations"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o["id"].as_i64().unwrap())
            .collect();
        assert!(ids.contains(&id), "{q} : {r}");
    }
    let r = e.get("alice", "/operations?q=telecom%20zzz").await.json();
    assert_eq!(nombre(&r, "operations"), 0);
    let r = e.get("bruno", "/operations?q=telecom").await.json();
    assert_eq!(nombre(&r, "operations"), 0);
    for q in ["", "%25", "_", &"a".repeat(101)] {
        let r = e.get("alice", &format!("/operations?q={q}")).await;
        assert_eq!(r.statut, StatusCode::BAD_REQUEST, "{q}");
    }
}

#[tokio::test]
async fn achat_compte_a_sa_date_d_achat() {
    let Some(e) = env().await else { return };
    e.importer("alice", &[("b.pdf", &passage_annee())]).await;
    let (operation, comptee): (chrono::NaiveDate, chrono::NaiveDate) = sqlx::query_as(
        "SELECT date_operation, date_comptee FROM operations WHERE sub = 'sub-alice' AND montant = 123456",
    )
    .fetch_one(e.state.pool())
    .await
    .unwrap();
    assert_eq!(operation.to_string(), "2026-01-02");
    assert_eq!(comptee.to_string(), "2025-12-30");
}

#[tokio::test]
async fn categories_fixes() {
    let Some(e) = env().await else { return };
    let r = e.get("alice", "/categories").await.json();
    assert_eq!(nombre(&r, "categories"), CATEGORIES.len());
    assert_eq!(
        r["categories"][0],
        json!({"key": "logement", "name": "Logement", "kind": "depense", "position": 0})
    );
    assert_eq!(
        r["categories"][11],
        json!({"key": "epargne", "name": "Épargne", "kind": "epargne", "position": 11})
    );
    assert_eq!(r["categories"][10]["kind"], "revenus");
    sqlx::query("INSERT INTO personnes (sub) VALUES ('sub-alice')")
        .execute(e.state.pool())
        .await
        .unwrap();
    for c in CATEGORIES {
        sqlx::query(
            "INSERT INTO commercants (sub, cle, nom, categorie) VALUES ('sub-alice', $1, $1, $1)",
        )
        .bind(c.cle)
        .execute(e.state.pool())
        .await
        .unwrap();
    }
    let refus = sqlx::query(
        "INSERT INTO commercants (sub, cle, nom, categorie) VALUES ('sub-alice', 'x', 'x', 'credit')",
    )
    .execute(e.state.pool())
    .await;
    assert!(refus.is_err());
}

#[tokio::test]
async fn categorie_du_commercant_appliquee_a_l_import_et_apres_suppression() {
    let Some(e) = env().await else { return };
    let r = e
        .importer("alice", &[("a.pdf", &trois_pages())])
        .await
        .json();
    let mars = r["results"][0]["statement"]["id"].as_i64().unwrap();
    assert_eq!(r["questions"], 12);
    let telecom = id_par_libelle(&e, "sub-alice", "PRLV SEPA TELECOM IMAGINAIRE SA").await;
    sqlx::query(
        "UPDATE commercants SET categorie = 'abonnements'
         WHERE id = (SELECT commercant_id FROM operations WHERE id = $1)",
    )
    .bind(telecom)
    .execute(e.state.pool())
    .await
    .unwrap();
    let r = e
        .importer("alice", &[("b.pdf", &passage_annee())])
        .await
        .json();
    assert_eq!(r["results"][0]["status"], "imported");
    let o = e
        .get("alice", &format!("/operations/{telecom}"))
        .await
        .json()["operation"]
        .clone();
    assert_eq!(
        (&o["category"], &o["category_source"]),
        (&json!("abonnements"), &json!("commercant"))
    );
    let classees = compter(
        &e,
        "SELECT count(*) FROM operations o JOIN commercants m ON m.id = o.commercant_id
         WHERE o.sub = $1 AND m.categorie = 'abonnements' AND o.categorie = 'abonnements'",
        "sub-alice",
    )
    .await;
    assert!(classees >= 1);
    assert_eq!(r["questions"], 16 - classees);

    sqlx::query("UPDATE operations SET categorie = 'divers', origine = 'manuelle' WHERE id = $1")
        .bind(telecom)
        .execute(e.state.pool())
        .await
        .unwrap();
    sqlx::query(
        "UPDATE commercants SET categorie = 'shopping'
         WHERE id = (SELECT commercant_id FROM operations WHERE id = $1)",
    )
    .bind(telecom)
    .execute(e.state.pool())
    .await
    .unwrap();
    let janvier = r["results"][0]["statement"]["id"].as_i64().unwrap();
    assert_eq!(
        e.appel(Some("alice"), "DELETE", &format!("/statements/{janvier}"))
            .await
            .statut,
        StatusCode::NO_CONTENT
    );
    let o = e
        .get("alice", &format!("/operations/{telecom}"))
        .await
        .json()["operation"]
        .clone();
    assert_eq!(
        (&o["category"], &o["category_source"]),
        (&json!("divers"), &json!("manuelle"))
    );
    assert_eq!(o["statement_id"], mars);
    let commercants = compter(
        &e,
        "SELECT count(*) FROM commercants WHERE sub = $1 AND categorie = 'shopping'",
        "sub-alice",
    )
    .await;
    assert_eq!(commercants, 1);
}

#[tokio::test]
async fn commercant_ambigu_ignore() {
    let Some(e) = env().await else { return };
    sqlx::query("INSERT INTO personnes (sub) VALUES ('sub-alice')")
        .execute(e.state.pool())
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO commercants (sub, cle, nom, categorie, ambigu)
         VALUES ('sub-alice', 'TELECOM IMAGINAIRE', 'Telecom Imaginaire', 'abonnements', true)",
    )
    .execute(e.state.pool())
    .await
    .unwrap();
    let r = e
        .importer("alice", &[("a.pdf", &trois_pages())])
        .await
        .json();
    assert_eq!(r["questions"], 12);
    let telecom = id_par_libelle(&e, "sub-alice", "PRLV SEPA TELECOM IMAGINAIRE SA").await;
    let o = e
        .get("alice", &format!("/operations/{telecom}"))
        .await
        .json()["operation"]
        .clone();
    assert_eq!(o["category"], Value::Null);
    assert_eq!(o["merchant_ambiguous"], true);
    assert_eq!(o["merchant_name"], "Telecom Imaginaire");
}

#[tokio::test]
async fn reimport_idempotent() {
    let Some(e) = env().await else { return };
    let premier = e
        .importer("alice", &[("a.pdf", &trois_pages())])
        .await
        .json();
    let id = premier["results"][0]["statement"]["id"].clone();
    assert_eq!(premier["results"][0]["status"], "imported");
    let meme_releve_autre_fichier = pdf(&pages(TROIS_PAGES), "autre export");
    assert_ne!(meme_releve_autre_fichier, trois_pages());
    let second = e
        .importer(
            "alice",
            &[
                ("a.pdf", &trois_pages()),
                ("copie.pdf", &meme_releve_autre_fichier),
                ("encore.pdf", &trois_pages()),
            ],
        )
        .await
        .json();
    for i in 0..3 {
        let r = &second["results"][i];
        assert_eq!(r["status"], "already_imported", "{i}");
        assert_eq!(r["statement"]["id"], id, "{i}");
        assert_eq!(r["statement"]["sha256"], import::empreinte(&trois_pages()));
    }
    assert_eq!(
        nombre(&e.get("alice", "/statements").await.json(), "statements"),
        1
    );
    assert_eq!(
        nombre(&e.get("alice", "/accounts").await.json(), "accounts"),
        1
    );
    assert_eq!(operations(&e, "sub-alice").await, 15);
    assert_eq!(second["questions"], 12);
}

#[tokio::test]
async fn releve_refuse_n_enregistre_rien() {
    let Some(e) = env().await else { return };
    let r = e
        .importer("alice", &[("faux.pdf", &pdf(&pages(TOTAL_FAUX), "a"))])
        .await
        .json();
    assert_eq!(r["results"][0]["status"], "rejected");
    assert_eq!(r["results"][0]["statement"], Value::Null);
    assert_eq!(
        nombre(&e.get("alice", "/statements").await.json(), "statements"),
        0
    );
    assert_eq!(
        nombre(&e.get("alice", "/accounts").await.json(), "accounts"),
        0
    );
    assert_eq!(operations(&e, "sub-alice").await, 0);
    assert_eq!(r["questions"], 0);
}

#[tokio::test]
async fn donnees_cloisonnees_par_personne() {
    let Some(e) = env().await else { return };
    let alice = e
        .importer("alice", &[("a.pdf", &trois_pages())])
        .await
        .json();
    let id_alice = alice["results"][0]["statement"]["id"].as_i64().unwrap();
    for chemin in ["/statements", "/accounts"] {
        let vu = e.get("bruno", chemin).await.json();
        let cle = chemin.trim_start_matches('/');
        assert_eq!(nombre(&vu, cle), 0, "{chemin}");
    }
    let operation_alice = id_par_libelle(&e, "sub-alice", "PRLV SEPA TELECOM IMAGINAIRE SA").await;
    assert_eq!(
        e.get("bruno", &format!("/operations/{operation_alice}"))
            .await
            .statut,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        e.appel(Some("bruno"), "DELETE", &format!("/statements/{id_alice}"))
            .await
            .statut,
        StatusCode::NOT_FOUND
    );
    assert_eq!(operations(&e, "sub-alice").await, 15);

    let bruno = e
        .importer("bruno", &[("a.pdf", &trois_pages())])
        .await
        .json();
    assert_eq!(bruno["results"][0]["status"], "imported");
    assert_eq!(bruno["questions"], 12);
    sqlx::query("UPDATE commercants SET categorie = 'abonnements' WHERE sub = 'sub-alice'")
        .execute(e.state.pool())
        .await
        .unwrap();
    let operation_bruno = id_par_libelle(&e, "sub-bruno", "PRLV SEPA TELECOM IMAGINAIRE SA").await;
    let mut tx = e.state.pool().begin().await.unwrap();
    crate::classement::classer_personne(&mut tx, &crate::testutil::coffre(), "sub-alice")
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(
        e.get("alice", &format!("/operations/{operation_alice}"))
            .await
            .json()["operation"]["category"],
        "abonnements"
    );
    assert_eq!(
        e.get("bruno", &format!("/operations/{operation_bruno}"))
            .await
            .json()["operation"]["category"],
        Value::Null
    );
    let communs: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM operations o JOIN commercants m ON m.id = o.commercant_id WHERE o.sub <> m.sub",
    )
    .fetch_one(e.state.pool())
    .await
    .unwrap();
    assert_eq!(communs, 0);
    let id_bruno = bruno["results"][0]["statement"]["id"].as_i64().unwrap();
    assert_ne!(id_bruno, id_alice);
    assert_ne!(
        bruno["results"][0]["statement"]["account_id"],
        alice["results"][0]["statement"]["account_id"]
    );
    assert_eq!(
        e.appel(Some("bruno"), "DELETE", &format!("/statements/{id_bruno}"))
            .await
            .statut,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        nombre(&e.get("bruno", "/accounts").await.json(), "accounts"),
        0
    );
    assert_eq!(
        nombre(&e.get("alice", "/statements").await.json(), "statements"),
        1
    );
    assert_eq!(
        nombre(&e.get("alice", "/accounts").await.json(), "accounts"),
        1
    );
    assert_eq!(operations(&e, "sub-alice").await, 15);
}

#[tokio::test]
async fn suppression_d_un_releve() {
    let Some(e) = env().await else { return };
    let r = e
        .importer(
            "alice",
            &[("a.pdf", &trois_pages()), ("b.pdf", &passage_annee())],
        )
        .await
        .json();
    let mars = r["results"][0]["statement"]["id"].as_i64().unwrap();
    let janvier = r["results"][1]["statement"]["id"].as_i64().unwrap();
    let app = &e.app;
    let supprimer = |id: String| async move {
        appel_sur(app, Some("alice"), "DELETE", &format!("/statements/{id}"))
            .await
            .statut
    };
    assert_eq!(supprimer(mars.to_string()).await, StatusCode::NO_CONTENT);
    assert_eq!(supprimer(mars.to_string()).await, StatusCode::NOT_FOUND);
    assert_eq!(supprimer("abc".into()).await, StatusCode::NOT_FOUND);
    assert_eq!(operations(&e, "sub-alice").await, 5);
    assert_eq!(
        nombre(&e.get("alice", "/accounts").await.json(), "accounts"),
        1
    );
    assert_eq!(supprimer(janvier.to_string()).await, StatusCode::NO_CONTENT);
    assert_eq!(
        nombre(&e.get("alice", "/accounts").await.json(), "accounts"),
        0
    );
    let orphelines: i64 = sqlx::query_scalar("SELECT count(*) FROM operations")
        .fetch_one(e.state.pool())
        .await
        .unwrap();
    assert_eq!(orphelines, 0);
    let de_nouveau = e
        .importer("alice", &[("a.pdf", &trois_pages())])
        .await
        .json();
    assert_eq!(de_nouveau["results"][0]["status"], "imported");
}

#[tokio::test]
async fn limites_de_l_envoi() {
    let Some(e) = env().await else { return };
    assert_eq!(
        e.importer("alice", &[]).await.statut,
        StatusCode::BAD_REQUEST
    );
    let vide = e.appel(Some("alice"), "POST", "/statements/import").await;
    assert_eq!(vide.statut, StatusCode::BAD_REQUEST);
    let trop: Vec<(&str, &[u8])> = vec![("x.txt", b"x".as_slice()); 24 + 1];
    let r = e.importer("alice", &trop).await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST, "{}", r.texte());
    let gros = vec![b'%'; (8 << 20) + 1];
    let r = e
        .importer("alice", &[("gros.pdf", &gros), ("a.pdf", &trois_pages())])
        .await
        .json();
    assert_eq!(r["results"][0]["error"]["code"], "too_large");
    assert_eq!(r["results"][1]["status"], "imported");
    let enorme = vec![b'%'; (32 << 20) + 1];
    let r = e.importer("alice", &[("enorme.pdf", &enorme)]).await;
    assert_eq!(r.statut, StatusCode::PAYLOAD_TOO_LARGE, "{}", r.texte());
    assert_eq!(
        nombre(&e.get("alice", "/statements").await.json(), "statements"),
        1
    );
}

#[tokio::test]
async fn requete_modifiante_avec_cookie_exige_une_origine_autorisee() {
    let Some(e) = env().await else { return };
    let appel = |origine: Option<&'static str>| {
        let mut b = axum::http::Request::builder()
            .method("DELETE")
            .uri("/statements/1")
            .header("cookie", "__Secure-plbls_sid=alice");
        if let Some(o) = origine {
            b = b.header("origin", o);
        }
        crate::testutil::requete(&e.app, b.body(axum::body::Body::empty()).unwrap())
    };
    assert_eq!(appel(None).await.statut, StatusCode::FORBIDDEN);
    assert_eq!(
        appel(Some("https://ailleurs.example")).await.statut,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        appel(Some("https://estompe.plbls.fr")).await.statut,
        StatusCode::NOT_FOUND
    );
}
