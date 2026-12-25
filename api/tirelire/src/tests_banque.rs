use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use aws_lc_rs::{
    encoding::AsDer,
    rsa::{KeyPair, KeySize, PublicKeyComponents},
    signature::KeyPair as _,
};
use axum::{body::Body, http::StatusCode};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use chrono::{Days, NaiveDate, Utc};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use serde_json::{Value, json};

use crate::{
    banque, cmb,
    config::ConfigBanque,
    testutil::{Env, Faux, Requete, TROIS_PAGES, env_avec, faux, pages, pdf, requete},
};

const BANQUE: &str = "Crédit Mutuel de Bretagne";
const RETOUR: &str = "https://tirelire-api.plbls.fr/bank/callback";
const APP: &str = "https://estompe.plbls.fr/#/tirelire/import";

struct Cle {
    pem: String,
    n: String,
    e: String,
}

fn cle() -> Cle {
    let paire = KeyPair::generate(KeySize::Rsa2048).unwrap();
    let der = paire.as_der().unwrap();
    let pem = format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        STANDARD.encode(der.as_ref())
    );
    let publique = PublicKeyComponents::<Vec<u8>>::from(paire.public_key());
    Cle {
        pem,
        n: URL_SAFE_NO_PAD.encode(&publique.n),
        e: URL_SAFE_NO_PAD.encode(&publique.e),
    }
}

fn jour(d: NaiveDate) -> String {
    d.to_string()
}

fn carte(date: NaiveDate, achat: NaiveDate, commercant: &str, montant: &str) -> Value {
    json!({
        "transaction_amount": { "amount": montant, "currency": "EUR" },
        "credit_debit_indicator": "DBIT",
        "status": "BOOK",
        "booking_date": jour(date),
        "value_date": jour(date),
        "remittance_information": [format!("CARTE {} {commercant}", achat.format("%d/%m"))],
    })
}

struct Banque {
    faux: Faux,
    expiree: Arc<AtomicBool>,
    releve: cmb::Releve,
}

impl Banque {
    fn requetes(&self, methode: &str, chemin: &str) -> Vec<Requete> {
        self.faux
            .requetes()
            .into_iter()
            .filter(|r| r.methode == methode && r.chemin == chemin)
            .collect()
    }
}

async fn fausse_banque(releve: cmb::Releve) -> Banque {
    let expiree = Arc::new(AtomicBool::new(false));
    let fin = expiree.clone();
    let iban = releve.compte.iban.clone();
    let debut = releve.debut;
    let arrete = releve.date_arrete;
    let faux = faux(move |r| {
        let corps = match (r.methode.as_str(), r.chemin.as_str()) {
            ("GET", "/aspsps") => json!({ "aspsps": [
                { "name": BANQUE, "country": "FR", "logo": "https://enablebanking.com/brands/FR/CMB/",
                  "bic": "CMBRFR2BXXX", "maximum_consent_validity": 15_552_000, "psu_types": ["personal"], "beta": false },
                { "name": "Banque Exemple", "country": "FR", "psu_types": ["personal"] },
            ]}),
            ("POST", "/auth") => json!({
                "url": "https://auth.enablebanking.com/ais/start?sessionid=a1",
                "authorization_id": "a1",
            }),
            ("POST", "/sessions") => json!({
                "session_id": "sess-1",
                "aspsp": { "name": BANQUE, "country": "FR" },
                "psu_type": "personal",
                "access": { "valid_until": "2030-01-01T00:00:00Z" },
                "accounts": [
                    { "uid": "uid-1", "account_id": { "iban": iban }, "name": "Compte courant", "currency": "EUR",
                      "account_servicer": { "bic_fi": "CMBRFR2BXXX" } },
                    { "uid": "uid-2", "account_id": {}, "name": "Carte sans IBAN", "currency": "EUR" },
                    { "uid": "uid-3", "account_id": { "iban": "GB00TEST" }, "name": "Livres", "currency": "GBP" },
                ],
            }),
            ("GET", "/accounts/uid-1/transactions") => {
                if fin.load(Ordering::SeqCst) {
                    return (
                        401,
                        json!({ "code": 401, "error": "EXPIRED_SESSION", "message": "Session is expired" })
                            .to_string()
                            .into_bytes(),
                    );
                }
                let avant = debut + Days::new(2);
                let apres = arrete + Days::new(3);
                json!({ "transactions": [
                    carte(avant, avant, "LIBRAIRIE AVANT", "8.00"),
                    carte(debut - Days::new(30), debut - Days::new(30), "ANCIENNE EPICERIE", "5.50"),
                    carte(apres, apres - Days::new(1), "BOULANGERIE DUPAIN RENNES", "4.20"),
                    {
                        "transaction_amount": { "amount": "99.00", "currency": "EUR" },
                        "credit_debit_indicator": "DBIT",
                        "status": "PDNG",
                        "booking_date": jour(apres),
                        "remittance_information": ["CARTE EN ATTENTE"],
                    },
                    {
                        "entry_reference": "SAL-1",
                        "transaction_amount": { "amount": "2100.00", "currency": "EUR" },
                        "credit_debit_indicator": "CRDT",
                        "status": "BOOK",
                        "booking_date": jour(apres),
                        "remittance_information": ["VIR SEPA SALAIRE"],
                        "debtor": { "name": "EMPLOYEUR EXEMPLE" },
                    },
                ]})
            }
            ("DELETE", "/sessions/sess-1") => json!({ "message": "OK" }),
            _ => return (404, b"{}".to_vec()),
        };
        (200, corps.to_string().into_bytes())
    })
    .await;
    Banque {
        faux,
        expiree,
        releve,
    }
}

async fn env_banque() -> Option<(Env, Banque, Cle)> {
    let releve = cmb::analyser(&pages(TROIS_PAGES)).unwrap();
    let b = fausse_banque(releve).await;
    let c = cle();
    let url = b.faux.url.clone();
    let pem = c.pem.clone();
    let e = env_avec(move |cfg| {
        cfg.banque = Some(ConfigBanque {
            url,
            app: "app-test".into(),
            cle: pem,
            retour: RETOUR.into(),
            app_url: APP.into(),
        });
    })
    .await?;
    Some((e, b, c))
}

async fn retour(e: &Env, requete_url: &str, qui: Option<&str>) -> String {
    let mut r = axum::http::Request::builder().uri(requete_url);
    if let Some(q) = qui {
        r = r.header("authorization", format!("Bearer {q}"));
    }
    let rep = requete(&e.app, r.body(Body::empty()).unwrap()).await;
    assert_eq!(rep.statut, StatusCode::SEE_OTHER, "{}", rep.texte());
    rep.entetes["location"].to_str().unwrap().to_string()
}

async fn lier(e: &Env, b: &Banque, qui: &str) -> String {
    let r = e
        .envoyer(qui, "POST", "/bank/links", &json!({ "bank": BANQUE }))
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(
        r.json()["url"],
        "https://auth.enablebanking.com/ais/start?sessionid=a1"
    );
    b.requetes("POST", "/auth").last().unwrap().json()["state"]
        .as_str()
        .unwrap()
        .to_string()
}

async fn attendre_synchro(e: &Env) {
    for _ in 0..100 {
        let fait: bool = sqlx::query_scalar("SELECT bool_or(synchro_le IS NOT NULL) FROM liaisons")
            .fetch_one(e.state.pool())
            .await
            .unwrap_or(false);
        if fait {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("première synchronisation non faite");
}

async fn synchronisees(e: &Env, sub: &str) -> Vec<(String, String, Option<String>)> {
    sqlx::query_as(
        "SELECT libelle, type, categorie FROM operations WHERE sub = $1 AND reference IS NOT NULL ORDER BY date_operation, libelle",
    )
    .bind(sub)
    .fetch_all(e.state.pool())
    .await
    .unwrap()
}

#[tokio::test]
async fn sans_configuration_la_banque_est_indisponible() {
    let Some(e) = env_avec(|_| {}).await else {
        return;
    };
    let r = e.get("alice", "/bank/links").await;
    assert_eq!(r.statut, StatusCode::OK);
    assert_eq!(r.json(), json!({ "enabled": false, "links": [] }));
    for (m, chemin) in [("GET", "/bank/banks"), ("POST", "/bank/links")] {
        let r = e
            .envoyer("alice", m, chemin, &json!({ "bank": BANQUE }))
            .await;
        assert_eq!(r.statut, StatusCode::SERVICE_UNAVAILABLE, "{m} {chemin}");
        assert_eq!(r.json()["error"], "bank_unavailable");
    }
    let r = e.appel(None, "GET", "/bank/callback?state=x&code=y").await;
    assert_eq!(r.statut, StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn pages_publiques() {
    let Some(e) = env_avec(|c| c.contact = Some("contact@exemple.fr".into())).await else {
        return;
    };
    for chemin in ["/privacy", "/terms"] {
        let r = e.appel(None, "GET", chemin).await;
        assert_eq!(r.statut, StatusCode::OK, "{chemin}");
        assert!(
            r.entetes["content-type"]
                .to_str()
                .unwrap()
                .starts_with("text/html")
        );
        assert!(r.texte().contains("Enable Banking"), "{chemin}");
        assert!(r.texte().contains("mailto:contact@exemple.fr"), "{chemin}");
    }
}

#[tokio::test]
async fn liaison_synchronisation_et_releve() {
    let Some((e, b, c)) = env_banque().await else {
        return;
    };

    let r = e.get("alice", "/bank/banks").await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(r.json()["banks"][1]["name"], BANQUE);
    let appel = &b.requetes("GET", "/aspsps")[0];
    assert!(appel.query.contains("country=FR"));
    let jeton = appel.entete("authorization");
    let jeton = jeton.strip_prefix("Bearer ").unwrap();
    let entete = decode_header(jeton).unwrap();
    assert_eq!(entete.alg, Algorithm::RS256);
    assert_eq!(entete.kid.as_deref(), Some("app-test"));
    let mut v = Validation::new(Algorithm::RS256);
    v.set_audience(&["api.enablebanking.com"]);
    v.set_issuer(&["enablebanking.com"]);
    let revendications = decode::<Value>(
        jeton,
        &DecodingKey::from_rsa_components(&c.n, &c.e).unwrap(),
        &v,
    )
    .unwrap()
    .claims;
    let duree = revendications["exp"].as_i64().unwrap() - revendications["iat"].as_i64().unwrap();
    assert!(duree > 0 && duree <= 86_400);

    let r = e
        .envoyer(
            "alice",
            "POST",
            "/bank/links",
            &json!({ "bank": "Banque Inconnue" }),
        )
        .await;
    assert_eq!(r.statut, StatusCode::BAD_REQUEST);
    assert_eq!(r.json()["error"], "unknown_bank");

    let etat = lier(&e, &b, "alice").await;
    let auth = b.requetes("POST", "/auth").last().unwrap().json();
    assert_eq!(auth["aspsp"], json!({ "name": BANQUE, "country": "FR" }));
    assert_eq!(auth["redirect_url"], RETOUR);
    assert_eq!(auth["psu_type"], "personal");
    assert_eq!(etat.len(), 64);
    let jusqu_au =
        chrono::DateTime::parse_from_rfc3339(auth["access"]["valid_until"].as_str().unwrap())
            .unwrap();
    let jours = (jusqu_au.with_timezone(&Utc) - Utc::now()).num_days();
    assert!((178..=180).contains(&jours), "{jours}");

    let lieu = retour(
        &e,
        &format!("/bank/callback?state={etat}&code=c-1"),
        Some("bruno"),
    )
    .await;
    assert_eq!(lieu, format!("{APP}?banque=refus"));
    assert!(b.requetes("POST", "/sessions").is_empty());
    let lieu = retour(&e, &format!("/bank/callback?state={etat}&code=c-1"), None).await;
    assert_eq!(lieu, format!("{APP}?banque=expiree"));

    let etat = lier(&e, &b, "alice").await;
    let lieu = retour(
        &e,
        &format!("/bank/callback?state={etat}&code=c-2"),
        Some("alice"),
    )
    .await;
    assert_eq!(lieu, format!("{APP}?banque=liee"));
    assert_eq!(
        b.requetes("POST", "/sessions")[0].json(),
        json!({ "code": "c-2" })
    );
    attendre_synchro(&e).await;
    let premiere = &b.requetes("GET", "/accounts/uid-1/transactions")[0];
    assert!(
        premiere.query.contains("strategy=longest"),
        "{}",
        premiere.query
    );

    let r = e.get("alice", "/bank/links").await.json();
    assert_eq!(r["enabled"], true);
    let lien = &r["links"][0];
    assert_eq!(lien["bank"], BANQUE);
    assert_eq!(lien["state"], "active");
    assert_eq!(lien["accounts"].as_array().unwrap().len(), 1);
    assert_eq!(lien["accounts"][0]["iban"], b.releve.compte.iban);
    assert_eq!(lien["accounts"][0]["name"], "Compte courant");
    assert_eq!(lien["accounts"][0]["operations"], 4);
    let aujourd_hui = Utc::now().date_naive();
    assert_eq!(lien["accounts"][0]["synced_through"], jour(aujourd_hui));
    let id = lien["id"].as_i64().unwrap();

    let ops = synchronisees(&e, "sub-alice").await;
    assert_eq!(ops.len(), 4, "{ops:?}");
    assert!(ops.iter().any(|o| o.0.contains("LIBRAIRIE AVANT")));
    let salaire = ops.iter().find(|o| o.0 == "VIR SEPA SALAIRE").unwrap();
    assert_eq!(
        (salaire.1.as_str(), salaire.2.as_deref()),
        ("virement", Some("revenus"))
    );
    let carte: (String, Option<NaiveDate>, Option<String>) = sqlx::query_as(
        "SELECT type, date_achat, commercant_brut FROM operations WHERE libelle LIKE '%DUPAIN%'",
    )
    .fetch_one(e.state.pool())
    .await
    .unwrap();
    assert_eq!(
        carte,
        (
            "carte".into(),
            Some(b.releve.date_arrete + Days::new(2)),
            Some("BOULANGERIE DUPAIN RENNES".into())
        )
    );

    let periodes = e.get("alice", "/periods").await.json();
    assert_eq!(periodes["known_through"], jour(aujourd_hui));
    let op = e
        .get(
            "alice",
            &format!("/operations/{}", {
                let id: i64 = sqlx::query_scalar(
                    "SELECT id FROM operations WHERE libelle = 'VIR SEPA SALAIRE'",
                )
                .fetch_one(e.state.pool())
                .await
                .unwrap();
                id
            }),
        )
        .await
        .json();
    assert_eq!(op["operation"]["statement_id"], Value::Null);

    let r = e
        .importer("alice", &[("a.pdf", &pdf(&pages(TROIS_PAGES), "a"))])
        .await;
    assert_eq!(
        r.json()["results"][0]["status"],
        "imported",
        "{}",
        r.texte()
    );
    let ops = synchronisees(&e, "sub-alice").await;
    assert_eq!(
        ops.len(),
        3,
        "le relevé remplace l'opération synchronisée de sa période : {ops:?}"
    );
    assert!(!ops.iter().any(|o| o.0.contains("LIBRAIRIE AVANT")));
    assert!(
        ops.iter().any(|o| o.0.contains("ANCIENNE EPICERIE")),
        "l'historique d'avant le relevé reste : {ops:?}"
    );
    let comptes: i64 = sqlx::query_scalar("SELECT count(*) FROM comptes WHERE sub = 'sub-alice'")
        .fetch_one(e.state.pool())
        .await
        .unwrap();
    assert_eq!(comptes, 1);

    let r = e
        .envoyer(
            "alice",
            "POST",
            &format!("/bank/links/{id}/sync"),
            &json!({}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(r.json()["error"], "too_soon");
    sqlx::query("DELETE FROM operations WHERE libelle LIKE '%ANCIENNE EPICERIE%'")
        .execute(e.state.pool())
        .await
        .unwrap();
    let bilan = banque::synchroniser(&e.state, id).await.unwrap();
    assert_eq!(
        bilan,
        banque::Bilan {
            ajoutees: 1,
            comptes: 1
        },
        "relevé déjà importé : seule l'opération hors de sa période est ajoutée"
    );
    let seconde = b.requetes("GET", "/accounts/uid-1/transactions");
    let depuis = aujourd_hui - Days::new(banque::RECOUVREMENT);
    assert!(
        seconde[1].query.contains(&format!("date_from={depuis}")),
        "{}",
        seconde[1].query
    );
    assert_eq!(synchronisees(&e, "sub-alice").await.len(), 3);

    assert_eq!(
        e.get("bruno", "/bank/links").await.json()["links"],
        json!([])
    );
    for (m, chemin) in [
        ("POST", format!("/bank/links/{id}/sync")),
        ("DELETE", format!("/bank/links/{id}")),
    ] {
        let r = e.envoyer("bruno", m, &chemin, &json!({})).await;
        assert_eq!(r.statut, StatusCode::NOT_FOUND, "{m} {chemin}");
    }

    b.expiree.store(true, Ordering::SeqCst);
    assert!(banque::synchroniser(&e.state, id).await.is_err());
    let lien = &e.get("alice", "/bank/links").await.json()["links"][0];
    assert_eq!(lien["state"], "expiree");
    assert_eq!(lien["error"], "expired_session");
    sqlx::query("UPDATE liaisons SET synchro_le = NULL")
        .execute(e.state.pool())
        .await
        .unwrap();
    let r = e
        .envoyer(
            "alice",
            "POST",
            &format!("/bank/links/{id}/sync"),
            &json!({}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::CONFLICT);
    assert_eq!(r.json()["error"], "link_inactive");

    let r = e
        .envoyer("alice", "DELETE", &format!("/bank/links/{id}"), &json!({}))
        .await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT);
    assert_eq!(b.requetes("DELETE", "/sessions/sess-1").len(), 1);
    assert_eq!(
        e.get("alice", "/bank/links").await.json()["links"],
        json!([])
    );
    assert_eq!(synchronisees(&e, "sub-alice").await.len(), 3);
    let r = e
        .envoyer(
            "alice",
            "DELETE",
            &format!("/statements/{}", {
                let id: i64 = sqlx::query_scalar("SELECT id FROM releves")
                    .fetch_one(e.state.pool())
                    .await
                    .unwrap();
                id
            }),
            &json!({}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::NO_CONTENT);
    let comptes: i64 = sqlx::query_scalar("SELECT count(*) FROM comptes WHERE sub = 'sub-alice'")
        .fetch_one(e.state.pool())
        .await
        .unwrap();
    assert_eq!(comptes, 1, "le compte garde ses opérations synchronisées");
}

#[tokio::test]
async fn classement_manuel_garde_a_l_import_du_releve() {
    let Some((e, b, _)) = env_banque().await else {
        return;
    };
    let etat = lier(&e, &b, "alice").await;
    retour(
        &e,
        &format!("/bank/callback?code=c1&state={etat}"),
        Some("alice"),
    )
    .await;
    attendre_synchro(&e).await;
    let op = b
        .releve
        .operations
        .iter()
        .find(|o| o.genre.cle() == "carte")
        .unwrap();
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO operations (sub, compte_id, reference, date_operation, date_valeur, type, section, libelle, montant, sens)
         SELECT 'sub-alice', id, 'lue-a-la-banque', $1, $1, 'carte', '', 'LU PAR LA BANQUE', $2, $3 FROM comptes
         RETURNING id",
    )
    .bind(op.date_operation)
    .bind(op.montant)
    .bind(op.sens.cle())
    .fetch_one(e.state.pool())
    .await
    .unwrap();
    let r = e
        .envoyer(
            "alice",
            "PUT",
            &format!("/operations/{id}/category"),
            &json!({ "category": "loisirs" }),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());

    let r = e
        .importer("alice", &[("a.pdf", &pdf(&pages(TROIS_PAGES), "a"))])
        .await;
    assert_eq!(r.json()["results"][0]["status"], "imported");
    let classees: Vec<(String, String)> = sqlx::query_as(
        "SELECT libelle, categorie FROM operations WHERE sub = 'sub-alice' AND origine = 'manuelle'",
    )
    .fetch_all(e.state.pool())
    .await
    .unwrap();
    assert_eq!(classees, [(op.libelle.clone(), "loisirs".to_string())]);
}

#[tokio::test]
async fn retour_annule_ou_incomplet() {
    let Some((e, b, _)) = env_banque().await else {
        return;
    };
    let etat = lier(&e, &b, "alice").await;
    let lieu = retour(
        &e,
        &format!("/bank/callback?state={etat}&error=access_denied&error_description=Cancelled"),
        None,
    )
    .await;
    assert_eq!(lieu, format!("{APP}?banque=annulee"));
    assert_eq!(
        retour(&e, "/bank/callback?code=x", None).await,
        format!("{APP}?banque=refus")
    );
    assert_eq!(
        retour(&e, "/bank/callback?state=inconnu&code=x", None).await,
        format!("{APP}?banque=expiree")
    );
    sqlx::query("UPDATE autorisations SET expire_le = now() - interval '1 minute'")
        .execute(e.state.pool())
        .await
        .unwrap();
    let etat = lier(&e, &b, "alice").await;
    sqlx::query("UPDATE autorisations SET expire_le = now() - interval '1 minute' WHERE etat = $1")
        .bind(&etat)
        .execute(e.state.pool())
        .await
        .unwrap();
    assert_eq!(
        retour(&e, &format!("/bank/callback?state={etat}&code=x"), None).await,
        format!("{APP}?banque=expiree")
    );
    assert!(b.requetes("POST", "/sessions").is_empty());
}
#[tokio::test]
async fn relier_demande_la_permission_sauf_si_deja_relie() {
    let Some((e, b, _)) = env_banque().await else {
        return;
    };
    e.droits
        .lock()
        .unwrap()
        .insert("sub-alice".to_string(), vec!["access"]);
    let demande = json!({ "bank": BANQUE });
    let r = e.get("alice", "/bank/links").await;
    assert_eq!(r.json()["enabled"], false);
    let r = e.envoyer("alice", "POST", "/bank/links", &demande).await;
    assert_eq!(r.statut, StatusCode::FORBIDDEN, "{}", r.texte());
    assert!(b.requetes("POST", "/auth").is_empty());

    sqlx::query("INSERT INTO personnes (sub) VALUES ('sub-alice') ON CONFLICT DO NOTHING")
        .execute(e.state.pool())
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO liaisons (sub, session, banque, pays, valide_jusqu_au)
         VALUES ('sub-alice', 'ancienne', $1, 'FR', now() - interval '1 day')",
    )
    .bind(BANQUE)
    .execute(e.state.pool())
    .await
    .unwrap();
    let r = e.get("alice", "/bank/links").await;
    assert_eq!(r.json()["enabled"], true);
    let r = e.envoyer("alice", "POST", "/bank/links", &demande).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
}
