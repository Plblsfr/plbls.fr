use axum::http::StatusCode;
use chrono::NaiveDate;
use serde_json::{Value, json};

use crate::{
    classement,
    depenses::BASE,
    testutil::{Env, TROIS_PAGES, env, pages, pdf},
};

fn d(texte: &str) -> NaiveDate {
    NaiveDate::parse_from_str(texte, "%Y-%m-%d").unwrap()
}

fn ids(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap().to_string())
        .collect()
}

fn ligne<'a>(resume: &'a Value, cle: &str) -> &'a Value {
    resume["categories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["key"] == cle)
        .unwrap_or(&Value::Null)
}

async fn classer(e: &Env, sub: &str, cles: &[(&str, &str)]) {
    for (cle, categorie) in cles {
        let n = sqlx::query("UPDATE commercants SET categorie = $3 WHERE sub = $1 AND cle = $2")
            .bind(sub)
            .bind(cle)
            .bind(categorie)
            .execute(e.state.pool())
            .await
            .unwrap()
            .rows_affected();
        assert_eq!(n, 1, "{cle}");
    }
    let mut tx = e.state.pool().begin().await.unwrap();
    classement::classer_personne(&mut tx, &crate::testutil::coffre(), sub)
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

struct Donnees<'a> {
    e: &'a Env,
    sub: &'a str,
    compte: i64,
    rang: i32,
}

impl<'a> Donnees<'a> {
    async fn nouvelles(e: &'a Env, sub: &'a str) -> Donnees<'a> {
        sqlx::query("INSERT INTO personnes (sub) VALUES ($1) ON CONFLICT DO NOTHING")
            .bind(sub)
            .execute(e.state.pool())
            .await
            .unwrap();
        let compte = sqlx::query_scalar(
            "INSERT INTO comptes (sub, banque, iban_chiffre, iban_empreinte) VALUES ($1, 'cmb', $2, $3) RETURNING id",
        )
        .bind(sub)
        .bind(crate::testutil::coffre().chiffrer("FR76000"))
        .bind(crate::testutil::coffre().empreinte("FR76000"))
        .fetch_one(e.state.pool())
        .await
        .unwrap();
        Donnees {
            e,
            sub,
            compte,
            rang: 0,
        }
    }

    async fn releve(&self, numero: i32, debut: &str, fin: &str) -> i64 {
        sqlx::query_scalar(
            "INSERT INTO releves (compte_id, sub, numero, annee, debut, date_arrete, ancien_solde,
                nouveau_solde, total_debits, total_credits, pages, empreinte, controle)
             VALUES ($1, $2, $3, extract(year FROM $5::date), $4, $5, 0, 0, 0, 0, 1, $3::text, '{}')
             RETURNING id",
        )
        .bind(self.compte)
        .bind(self.sub)
        .bind(numero)
        .bind(d(debut))
        .bind(d(fin))
        .fetch_one(self.e.state.pool())
        .await
        .unwrap()
    }

    async fn operation(
        &mut self,
        releve: i64,
        date: &str,
        sens: &str,
        montant: i64,
        cle: &str,
        categorie: Option<&str>,
    ) {
        self.rang += 1;
        let commercant: i64 = sqlx::query_scalar(
            "INSERT INTO commercants (sub, cle, nom) VALUES ($1, $2, $2)
             ON CONFLICT (sub, cle) DO UPDATE SET nom = EXCLUDED.nom RETURNING id",
        )
        .bind(self.sub)
        .bind(cle)
        .fetch_one(self.e.state.pool())
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO operations (sub, compte_id, releve_id, rang, page, date_operation, date_valeur,
                type, section, libelle, montant, sens, commercant_id, categorie, origine)
             VALUES ($1, $2, $3, $4, 1, $5, $5, 'autre', 'S', $6, $7, $8, $9, $10,
                CASE WHEN $10::text IS NULL THEN NULL ELSE 'manuelle' END)",
        )
        .bind(self.sub)
        .bind(self.compte)
        .bind(releve)
        .bind(self.rang)
        .bind(d(date))
        .bind(cle)
        .bind(montant)
        .bind(sens)
        .bind(commercant)
        .bind(categorie)
        .execute(self.e.state.pool())
        .await
        .unwrap();
    }
}

async fn semestre(e: &Env, sub: &str) {
    let mut x = Donnees::nouvelles(e, sub).await;
    let ancien = x.releve(1, "2024-05-31", "2024-06-30").await;
    x.operation(
        ancien,
        "2024-06-15",
        "debit",
        4_800,
        "ASSURANCE",
        Some("divers"),
    )
    .await;
    let fins = [
        "2024-12-31",
        "2025-01-31",
        "2025-02-28",
        "2025-03-31",
        "2025-04-30",
        "2025-05-31",
        "2025-06-30",
    ];
    for (i, bornes) in fins.windows(2).enumerate() {
        let mois = i + 1;
        let numero = i32::try_from(mois).unwrap() + 1;
        let r = x.releve(numero, bornes[0], bornes[1]).await;
        let jour = |j: u32| format!("2025-{mois:02}-{j:02}");
        x.operation(
            r,
            &jour(5),
            "debit",
            1_399,
            "STREAMING",
            Some("abonnements"),
        )
        .await;
        let courses = 10_000 * i64::try_from(mois).unwrap();
        x.operation(r, &jour(20), "debit", courses, "MARCHE", Some("courses"))
            .await;
        if mois <= 3 {
            x.operation(r, &jour(10), "debit", 3_000, "SALLE", Some("loisirs"))
                .await;
        }
        match mois {
            3 => {
                x.operation(r, &jour(10), "credit", 5_000, "CAF", Some("revenus"))
                    .await;
                x.operation(r, &jour(31), "credit", 200_000, "PAIE", Some("revenus"))
                    .await;
            }
            4 => {}
            _ => {
                x.operation(r, &jour(27), "credit", 200_000, "PAIE", Some("revenus"))
                    .await;
            }
        }
        if mois >= 4 {
            x.operation(r, &jour(1), "debit", 10_000, "LIVRET", Some("epargne"))
                .await;
        }
        if mois == 6 {
            x.operation(r, &jour(14), "debit", 5_000, "ASSURANCE", Some("divers"))
                .await;
            x.operation(r, &jour(2), "debit", 700, "INCONNU", None)
                .await;
        }
    }
    sqlx::query("UPDATE operations SET type = 'carte' WHERE libelle = 'MARCHE' AND sub = $1")
        .bind(sub)
        .execute(e.state.pool())
        .await
        .unwrap();
}

#[tokio::test]
async fn reglage_de_periode() {
    let Some(e) = env().await else { return };
    let defaut = json!({"period": "calendaire", "start_day": null});
    assert_eq!(e.get("alice", "/settings").await.json(), defaut);
    let r = e
        .envoyer(
            "alice",
            "PUT",
            "/settings",
            &json!({"period": "jour", "start_day": 5}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(r.json(), json!({"period": "jour", "start_day": 5}));
    assert_eq!(
        e.get("alice", "/settings").await.json(),
        json!({"period": "jour", "start_day": 5})
    );
    for corps in [
        json!({"period": "jour", "start_day": 0}),
        json!({"period": "jour", "start_day": 29}),
        json!({"period": "jour"}),
        json!({"period": "jour", "start_day": "5"}),
        json!({"period": "jour", "start_day": 5.5}),
        json!({"period": "calendaire", "start_day": 3}),
        json!({"period": "mensuel"}),
        json!({"start_day": 3}),
        json!([]),
    ] {
        let r = e.envoyer("alice", "PUT", "/settings", &corps).await;
        assert_eq!(r.statut, StatusCode::BAD_REQUEST, "{corps}");
        assert_eq!(r.json()["error"], "invalid", "{corps}");
    }
    assert_eq!(
        e.get("alice", "/settings").await.json(),
        json!({"period": "jour", "start_day": 5})
    );
    let r = e
        .envoyer(
            "alice",
            "PUT",
            "/settings",
            &json!({"period": "paie", "start_day": null}),
        )
        .await;
    assert_eq!(r.json(), json!({"period": "paie", "start_day": null}));
    let base: (String, Option<i32>) =
        sqlx::query_as("SELECT periode, jour_debut FROM personnes WHERE sub = 'sub-alice'")
            .fetch_one(e.state.pool())
            .await
            .unwrap();
    assert_eq!(base, ("paie".to_string(), None));
    assert_eq!(e.get("bruno", "/settings").await.json(), defaut);
}

#[tokio::test]
async fn accueil_et_detail_sur_un_releve_importe() {
    let Some(e) = env().await else { return };
    e.importer("alice", &[("a.pdf", &pdf(&pages(TROIS_PAGES), "a"))])
        .await;
    classer(
        &e,
        "sub-alice",
        &[
            ("TELECOM IMAGINAIRE", "abonnements"),
            ("ECH PRET", "logement"),
            ("ATELIER DES LUTINS", "revenus"),
            ("JEUX EN LIGNE FICTIFS FICTIVILLE", "loisirs"),
            ("CINE ETOILE RENNES", "loisirs"),
            ("BOULANGERIE DUPAIN RENNES", "courses"),
            ("MUTUELLE DU PHARE", "sante"),
            ("DURAND LOUISE", "sante"),
            ("BERNARD PAUL", "epargne"),
        ],
    )
    .await;

    let p = e.get("alice", "/periods").await.json();
    assert_eq!(p["known_through"], "2025-03-07");
    assert_eq!(ids(&p["periods"]), ["2025-03-01", "2025-02-01"]);
    assert_eq!(
        p["periods"][0],
        json!({"id": "2025-03-01", "start": "2025-03-01", "end": "2025-03-31", "label": "mars 2025",
            "current": true, "complete": false})
    );
    assert_eq!(
        (&p["periods"][1]["current"], &p["periods"][1]["complete"]),
        (&json!(false), &json!(false))
    );

    let fev = e.get("alice", "/summary?period=2025-02-01").await;
    assert_eq!(fev.statut, StatusCode::OK, "{}", fev.texte());
    let fev = fev.json();
    assert_eq!(fev["period"]["id"], "2025-02-01");
    assert_eq!(fev["known_through"], "2025-03-07");
    assert_eq!(fev["total"], 1_999 + 875 + 460 - 1_240 + 4_115);
    assert_eq!(fev["income"], 190_000);
    assert_eq!(fev["savings"], 3_700);
    assert_eq!(fev["previous"], Value::Null);
    assert_eq!(fev["average"], Value::Null);
    let cles: Vec<&str> = fev["categories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["key"].as_str().unwrap())
        .collect();
    assert_eq!(
        cles,
        [
            "abonnements",
            "loisirs",
            "courses",
            "impots_banque",
            "sante"
        ]
    );
    assert_eq!(ligne(&fev, "loisirs")["amount"], 875);
    assert_eq!(ligne(&fev, "loisirs")["operations"], 3);
    assert_eq!(ligne(&fev, "sante")["amount"], -1_240);
    assert_eq!(ligne(&fev, "abonnements")["name"], "Abonnements");
    assert_eq!(
        fev["to_confirm"],
        json!({"key": "a_confirmer", "name": "À classer", "amount": 3_865, "share_bp": 6_225,
            "operations": 2})
    );
    let lignes = fev["categories"].as_array().unwrap();
    let somme: i64 = lignes
        .iter()
        .map(|l| l["amount"].as_i64().unwrap())
        .sum::<i64>()
        + fev["to_confirm"]["amount"].as_i64().unwrap();
    assert_eq!(somme, fev["total"].as_i64().unwrap());
    let parts: i64 = lignes
        .iter()
        .map(|l| l["share_bp"].as_i64().unwrap())
        .sum::<i64>()
        + fev["to_confirm"]["share_bp"].as_i64().unwrap();
    assert_eq!(parts, BASE);
    let questions: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM operations WHERE sub = 'sub-alice' AND categorie IS NULL",
    )
    .fetch_one(e.state.pool())
    .await
    .unwrap();
    assert_eq!(fev["questions"], questions);
    assert_eq!(questions, 4);

    let mars = e.get("alice", "/summary").await.json();
    assert_eq!(mars["period"]["id"], "2025-03-01");
    assert_eq!(mars["period"]["current"], true);
    assert_eq!(mars["total"], 25_000 + 45_000 + 5_885 + 500);
    assert_eq!(mars["income"], 0);
    let avant = &mars["previous"];
    assert_eq!(avant["period"], p["periods"][1]);
    assert_eq!(
        (&avant["total"], &avant["difference"], &avant["change_bp"]),
        (&json!(6_209), &json!(76_385 - 6_209), &json!(113_023))
    );
    let meme_jour = &avant["same_day"];
    assert_eq!(meme_jour["date"], "2025-02-07");
    assert_eq!(meme_jour["total"], 0);
    assert_eq!(meme_jour["difference"], 76_385);
    assert_eq!(meme_jour["categories"], json!([]));
    assert_eq!(
        e.get("alice", "/summary?period=2025-03-31").await.json(),
        mars
    );

    let loisirs = e
        .get("alice", "/summary/categories/loisirs?period=2025-02-01")
        .await
        .json();
    assert_eq!(
        loisirs["category"],
        json!({"key": "loisirs", "name": "Loisirs", "kind": "depense", "position": 6})
    );
    assert_eq!(loisirs["total"], 875);
    assert_eq!(loisirs["period"]["id"], "2025-02-01");
    let dates: Vec<(&str, &str)> = loisirs["operations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| {
            (
                o["counted_date"].as_str().unwrap(),
                o["direction"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        dates,
        [
            ("2025-02-20", "credit"),
            ("2025-02-19", "debit"),
            ("2025-02-15", "debit")
        ]
    );
    assert_eq!(loisirs["operations"][0]["category"], "loisirs");
    let a_confirmer = e
        .get("alice", "/summary/categories/a_confirmer?period=2025-02-14")
        .await
        .json();
    assert_eq!(a_confirmer["category"]["key"], "a_confirmer");
    assert_eq!(a_confirmer["total"], 3_865);
    assert_eq!(a_confirmer["operations"].as_array().unwrap().len(), 2);
    for o in a_confirmer["operations"].as_array().unwrap() {
        assert_eq!(o["direction"], "debit");
        assert_eq!(o["category"], Value::Null);
    }
    let revenus = e
        .get("alice", "/summary/categories/revenus?period=2025-02-01")
        .await
        .json();
    assert_eq!(revenus["total"], 190_000);
    let sante = e.get("alice", "/summary/categories/sante").await.json();
    assert_eq!(sante["total"], 45_000);
    assert_eq!(sante["period"]["id"], "2025-03-01");

    for (chemin, statut) in [
        ("/summary/categories/voyages", StatusCode::NOT_FOUND),
        ("/summary/categories/Loisirs", StatusCode::NOT_FOUND),
        (
            "/summary/categories/loisirs?period=2024-01-01",
            StatusCode::NOT_FOUND,
        ),
        (
            "/summary/categories/loisirs?period=fevrier",
            StatusCode::BAD_REQUEST,
        ),
        ("/summary?period=2025-04-01", StatusCode::NOT_FOUND),
        ("/summary?period=2025-02-30", StatusCode::BAD_REQUEST),
        ("/summary?period=", StatusCode::BAD_REQUEST),
    ] {
        assert_eq!(e.get("alice", chemin).await.statut, statut, "{chemin}");
    }

    e.envoyer(
        "alice",
        "PUT",
        "/settings",
        &json!({"period": "jour", "start_day": 8}),
    )
    .await;
    let p = e.get("alice", "/periods").await.json();
    assert_eq!(ids(&p["periods"]), ["2025-02-08"]);
    assert_eq!(p["periods"][0]["label"], "8 février – 7 mars 2025");
    assert_eq!(p["periods"][0]["current"], false);
    assert_eq!(p["periods"][0]["complete"], true);
    let tout = e.get("alice", "/summary").await.json();
    assert_eq!(tout["total"], 6_209 + 76_385);
}

#[tokio::test]
async fn evolution_moyenne_et_paie_sur_plusieurs_mois() {
    let Some(e) = env().await else { return };
    semestre(&e, "sub-alice").await;
    let p = e.get("alice", "/periods").await.json();
    let liste = p["periods"].as_array().unwrap();
    assert_eq!(liste.len(), 13);
    assert_eq!(liste[0]["id"], "2025-06-01");
    assert_eq!(liste[12]["id"], "2024-06-01");
    let completes: Vec<String> = liste
        .iter()
        .filter(|p| p["complete"] == true)
        .map(|p| p["id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(
        completes,
        [
            "2025-06-01",
            "2025-05-01",
            "2025-04-01",
            "2025-03-01",
            "2025-02-01",
            "2025-01-01",
            "2024-06-01"
        ]
    );
    assert!(liste.iter().all(|p| p["current"] == false));

    let juin = e.get("alice", "/summary").await.json();
    assert_eq!(juin["total"], 1_399 + 60_000 + 5_000 + 700);
    assert_eq!(juin["savings"], 10_000);
    assert_eq!(juin["income"], 200_000);
    assert_eq!(juin["questions"], 1);
    assert_eq!(juin["previous"]["total"], 51_399);
    assert_eq!(juin["previous"]["difference"], 67_099 - 51_399);
    assert_eq!(
        juin["average"],
        json!({"periods": ["2025-03-01", "2025-04-01", "2025-05-01"], "total": 42_399,
            "difference": 67_099 - 42_399, "change_bp": 5_826})
    );
    let mars = e.get("alice", "/summary?period=2025-03-01").await.json();
    assert_eq!(mars["income"], 205_000);
    assert_eq!(
        mars["average"]["periods"],
        json!(["2024-06-01", "2025-01-01", "2025-02-01"])
    );
    assert_eq!(mars["average"]["total"], (4_800 + 14_399 + 24_399 + 1) / 3);

    let h = e.get("alice", "/history").await.json();
    let periodes = h["periods"].as_array().unwrap();
    assert_eq!(periodes.len(), 12);
    assert_eq!(periodes[0]["id"], "2024-07-01");
    assert_eq!(periodes[11]["id"], "2025-06-01");
    assert_eq!(periodes[0]["total"], 0);
    assert_eq!(periodes[0]["complete"], false);
    let totaux: Vec<i64> = periodes[6..]
        .iter()
        .map(|p| p["total"].as_i64().unwrap())
        .collect();
    assert_eq!(totaux, [14_399, 24_399, 34_399, 41_399, 51_399, 67_099]);
    for p in periodes {
        let cats = p["categories"].as_array().unwrap();
        assert_eq!(cats.len(), 10);
        let somme: i64 = cats
            .iter()
            .map(|c| c["amount"].as_i64().unwrap())
            .sum::<i64>()
            + p["to_confirm"].as_i64().unwrap();
        assert_eq!(somme, p["total"].as_i64().unwrap(), "{}", p["id"]);
    }
    assert_eq!(
        periodes[11]["categories"][1],
        json!({"key": "courses", "amount": 60_000})
    );
    assert_eq!(periodes[11]["to_confirm"], 700);
    assert_eq!(periodes[11]["savings"], 10_000);

    let a = e.get("alice", "/subscriptions").await.json();
    assert_eq!(a["known_through"], "2025-06-30");
    assert_eq!(a["monthly_total"], 1_399 + 408);
    let s = a["subscriptions"].as_array().unwrap();
    assert_eq!(s.len(), 2, "{a}");
    assert_eq!(
        (
            &s[0]["name"],
            &s[0]["cadence"],
            &s[0]["amount"],
            &s[0]["occurrences"],
            &s[0]["next"],
            &s[0]["monthly"],
            &s[0]["category"]
        ),
        (
            &json!("STREAMING"),
            &json!("monthly"),
            &json!(1_399),
            &json!(6),
            &json!("2025-07-05"),
            &json!(1_399),
            &json!("abonnements")
        )
    );
    assert_eq!(
        (
            &s[1]["name"],
            &s[1]["cadence"],
            &s[1]["amount"],
            &s[1]["first"],
            &s[1]["last"],
            &s[1]["next"],
            &s[1]["monthly"]
        ),
        (
            &json!("ASSURANCE"),
            &json!("yearly"),
            &json!(4_900),
            &json!("2024-06-15"),
            &json!("2025-06-14"),
            &json!("2026-06-14"),
            &json!(408)
        )
    );

    e.envoyer("alice", "PUT", "/settings", &json!({"period": "paie"}))
        .await;
    let p = e.get("alice", "/periods").await.json();
    assert_eq!(
        ids(&p["periods"])[..5],
        [
            "2025-06-27",
            "2025-05-27",
            "2025-04-30",
            "2025-03-31",
            "2025-02-27"
        ]
    );
    assert_eq!(p["periods"][0]["current"], true);
    assert_eq!(p["periods"][0]["end"], "2025-07-26");
    assert_eq!(p["periods"][2]["end"], "2025-05-26");
    let paie = e.get("alice", "/summary?period=2025-04-30").await.json();
    assert_eq!(paie["period"]["label"], "30 avril – 26 mai 2025");
    assert_eq!(paie["total"], 1_399 + 50_000);
    assert_eq!(paie["income"], 0);
    assert_eq!(paie["savings"], 10_000);
}

#[tokio::test]
async fn tableau_cloisonne_par_personne() {
    let Some(e) = env().await else { return };
    semestre(&e, "sub-alice").await;
    let vide = e.get("bruno", "/summary").await;
    assert_eq!(vide.statut, StatusCode::OK);
    let vide = vide.json();
    assert_eq!(vide["period"], Value::Null);
    assert_eq!(vide["total"], 0);
    assert_eq!(vide["questions"], 0);
    assert_eq!(vide["categories"], json!([]));
    assert_eq!(
        e.get("bruno", "/periods").await.json()["periods"],
        json!([])
    );
    assert_eq!(
        e.get("bruno", "/history").await.json()["periods"],
        json!([])
    );
    assert_eq!(
        e.get("bruno", "/subscriptions").await.json(),
        json!({"subscriptions": [], "monthly_total": 0, "known_through": null})
    );
    for chemin in [
        "/summary/categories/courses",
        "/summary/categories/courses?period=2025-06-01",
        "/summary?period=2025-06-01",
    ] {
        assert_eq!(
            e.get("bruno", chemin).await.statut,
            StatusCode::NOT_FOUND,
            "{chemin}"
        );
    }

    e.importer("bruno", &[("a.pdf", &pdf(&pages(TROIS_PAGES), "a"))])
        .await;
    e.envoyer(
        "alice",
        "PUT",
        "/settings",
        &json!({"period": "jour", "start_day": 3}),
    )
    .await;
    let b = e.get("bruno", "/summary").await.json();
    assert_eq!(b["period"]["id"], "2025-03-01");
    assert_eq!(b["known_through"], "2025-03-07");
    assert_eq!(b["questions"], 12);
    assert_eq!(b["total"], 76_385);
    assert_eq!(b["income"], 0);
    let detail = e
        .get("bruno", "/summary/categories/a_confirmer")
        .await
        .json();
    assert_eq!(detail["total"], b["to_confirm"]["amount"]);
    assert!(
        detail["operations"]
            .as_array()
            .unwrap()
            .iter()
            .all(|o| o["merchant_name"] != "MARCHE")
    );
    assert_eq!(
        e.get("bruno", "/subscriptions").await.json()["subscriptions"],
        json!([])
    );
    let a = e.get("alice", "/summary").await.json();
    assert_eq!(a["period"]["id"], "2025-06-03");
    assert_eq!(a["known_through"], "2025-06-30");
}
