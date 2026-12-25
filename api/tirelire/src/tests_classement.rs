use std::time::Duration;

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::postgres::PgPoolOptions;

use crate::{
    classement::{self, Commercant, Decision, Epargne, Operation, decider, regle_de_type},
    config::Config,
    etat::AppState,
    normalisation, questions, routes,
    sirene::{self, Echec, Requete, Sirene, choisir, requete},
    testutil::{
        self, Env, PASSAGE_ANNEE, Requete as Recue, TROIS_PAGES, droits_par_defaut, env, faux,
        faux_aegis, faux_gateway, pages, pdf, postgres,
    },
};

fn op<'a>(genre: &'a str, libelle: &'a str, details: &'a [String], sens: &'a str) -> Operation<'a> {
    Operation {
        genre,
        section: "VIREMENTS EMIS ET PRELEVEMENTS",
        libelle,
        details,
        sens,
    }
}

type Cas = (
    &'static str,
    &'static str,
    &'static [&'static str],
    &'static str,
    Option<&'static str>,
);

fn regle(genre: &str, libelle: &str, details: &[&str], sens: &str) -> Option<&'static str> {
    let details: Vec<String> = details.iter().map(|d| d.to_string()).collect();
    regle_de_type(&op(genre, libelle, &details, sens), &Epargne::default())
}

#[test]
fn regles_de_type_et_mots_generiques() {
    let cas: [Cas; 19] = [
        (
            "echeance_pret",
            "ECH PRET 0000AB00000001",
            &[],
            "debit",
            Some("logement"),
        ),
        (
            "prelevement",
            "PRLV SEPA BANQUE ECHEANCE PRET IMMO",
            &[],
            "debit",
            Some("logement"),
        ),
        (
            "cotisation",
            "F COTISATION OFFRE FICTIVE",
            &[],
            "debit",
            Some("impots_banque"),
        ),
        (
            "autre",
            "COMMISSION D INTERVENTION",
            &[],
            "debit",
            Some("impots_banque"),
        ),
        (
            "autre",
            "AGIOS TRIMESTRE",
            &[],
            "debit",
            Some("impots_banque"),
        ),
        (
            "prelevement",
            "PRLV SEPA DGFIP IMPOT 2025",
            &[],
            "debit",
            Some("impots_banque"),
        ),
        (
            "prelevement",
            "PRLV SEPA DIRECTION GENERALE",
            &["TAXE FONCIERE 2025"],
            "debit",
            Some("impots_banque"),
        ),
        (
            "virement",
            "VIR DGFIP REMBOURSEMENT",
            &[],
            "credit",
            Some("impots_banque"),
        ),
        (
            "virement",
            "VIR VERS LIVRET BLEU",
            &[],
            "debit",
            Some("epargne"),
        ),
        (
            "virement_instantane",
            "VIR INST DE LDDS",
            &[],
            "credit",
            Some("epargne"),
        ),
        (
            "virement",
            "VIR PEL MME LEGRAND",
            &[],
            "debit",
            Some("epargne"),
        ),
        (
            "virement",
            "VIR ATELIER DES LUTINS SARL",
            &["SALAIRE FEVRIER 000123456"],
            "credit",
            Some("revenus"),
        ),
        (
            "virement",
            "VIR ATELIER DES LUTINS",
            &["SALAIRE NET IMPOT PRELEVE"],
            "credit",
            Some("revenus"),
        ),
        (
            "virement",
            "VIR CAF D ILLE ET VILAINE",
            &[],
            "credit",
            Some("revenus"),
        ),
        (
            "virement",
            "VIR FRANCE TRAVAIL",
            &["ALLOCATION"],
            "credit",
            Some("revenus"),
        ),
        (
            "virement",
            "VIR CARSAT BRETAGNE RETRAITE",
            &[],
            "credit",
            Some("revenus"),
        ),
        ("virement", "VIR SALAIRE NOUNOU", &[], "debit", None),
        (
            "carte",
            "CARTE 08/02 BOULANGERIE DUPAIN RENNES",
            &[],
            "debit",
            None,
        ),
        (
            "virement_instantane",
            "VIR INST vers BERNARD PAUL",
            &["Cadeau"],
            "debit",
            None,
        ),
    ];
    for (genre, libelle, details, sens, attendu) in cas {
        assert_eq!(regle(genre, libelle, details, sens), attendu, "{libelle}");
    }
    let details: Vec<String> = vec![];
    let frais = Operation {
        genre: "autre",
        section: "SERVICES ET FRAIS BANCAIRES",
        libelle: "OFFRE FICTIVE",
        details: &details,
        sens: "debit",
    };
    assert_eq!(
        regle_de_type(&frais, &Epargne::default()),
        Some("impots_banque")
    );
    assert_eq!(
        regle("carte", "CARTE 01/02 FRAIS DE PORT", &[], "debit"),
        None
    );
}

#[test]
fn virement_vers_un_compte_d_epargne_de_la_personne() {
    let epargne = Epargne::new(&[
        (
            "FR76 1234 5678 9001 9999 8888 777".to_string(),
            "99998888 77".to_string(),
        ),
        ("FR00".to_string(), "12".to_string()),
    ]);
    let details = vec!["VERS FR7612345678900199998888777".to_string()];
    let o = op("virement", "VIR MME LEGRAND CAMILLE", &details, "debit");
    assert_eq!(regle_de_type(&o, &epargne), Some("epargne"));
    let details = vec!["COMPTE 99998888 77".to_string()];
    let o = op(
        "virement_instantane",
        "VIR INST vers LEGRAND",
        &details,
        "credit",
    );
    assert_eq!(regle_de_type(&o, &epargne), Some("epargne"));
    let o = op("virement", "VIR MME LEGRAND CAMILLE", &details, "debit");
    assert_eq!(regle_de_type(&o, &Epargne::default()), None);
    let o = op("prelevement", "PRLV FR12 AUTRE", &[], "debit");
    assert_eq!(regle_de_type(&o, &epargne), None);
}

#[test]
fn ordre_des_regles() {
    let rien: Vec<String> = vec![];
    let salaire = vec!["SALAIRE".to_string()];
    let e = Epargne::default();
    let carte = op("carte", "CARTE 01/02 STATION RELAIS", &rien, "debit");
    let vir = op("virement", "VIR EMPLOYEUR", &salaire, "credit");
    let m = |categorie, ambigu, naf| {
        Some(Commercant {
            categorie,
            ambigu,
            naf,
        })
    };
    assert_eq!(
        decider(&vir, m(Some("divers"), false, Some("56.10A")), &e),
        Decision::Classer(Some(("divers", "commercant")))
    );
    assert_eq!(
        decider(&vir, m(None, false, Some("56.10A")), &e),
        Decision::Classer(Some(("revenus", "type")))
    );
    assert_eq!(
        decider(&carte, m(None, false, Some("56.10A")), &e),
        Decision::Classer(Some(("restaurants", "sirene")))
    );
    assert_eq!(
        decider(&carte, m(None, false, Some("47.30Z")), &e),
        Decision::Classer(None)
    );
    assert_eq!(
        decider(&carte, m(Some("transport"), true, None), &e),
        Decision::Garder
    );
    assert_eq!(decider(&vir, m(None, true, None), &e), Decision::Garder);
    assert_eq!(decider(&carte, None, &e), Decision::Classer(None));
    assert_eq!(
        decider(&vir, None, &e),
        Decision::Classer(Some(("revenus", "type")))
    );
    assert_eq!(
        decider(&carte, m(Some("inconnue"), false, None), &e),
        Decision::Classer(None)
    );
}

fn req(nom: &str, commune: Option<&str>) -> Requete {
    Requete {
        nom: nom.to_string(),
        commune: commune.map(str::to_string),
    }
}

#[test]
fn nom_et_commune_extraits_du_commercant_de_carte() {
    for (brut, nom, commune) in [
        (
            "BOULANGERIE DUPAIN RENNES",
            "BOULANGERIE DUPAIN",
            Some("RENNES"),
        ),
        ("CINE ETOILE 35 RENNES", "CINE ETOILE", Some("RENNES")),
        (
            "VOYAGES DU LARGE 29 QUIMPER",
            "VOYAGES DU LARGE",
            Some("QUIMPER"),
        ),
        (
            "EPICERIE DU COIN LORIENT",
            "EPICERIE DU COIN",
            Some("LORIENT"),
        ),
        ("RELAIS PLERNEUF", "RELAIS", Some("PLERNEUF")),
        (
            "CARREFOUR LA ROCHE SUR YON",
            "CARREFOUR",
            Some("LA ROCHE SUR YON"),
        ),
        (
            "PHARMACIE DU PORT ST MALO",
            "PHARMACIE DU PORT",
            Some("SAINT MALO"),
        ),
        ("LECLERC SAINT-GREGOIRE", "LECLERC", Some("SAINT GREGOIRE")),
        ("BAR LE MANS", "BAR", Some("LE MANS")),
        ("MONOP PARIS CEDEX FR", "MONOP", Some("PARIS")),
        ("Café Tamis Villeneuve", "CAFE TAMIS", Some("VILLENEUVE")),
        ("LIVREO*CMD 88213 REF0KX72", "LIVREO", Some("CMD")),
        ("AMAZON", "AMAZON", None),
    ] {
        let t = normalisation::tiers("carte", "", Some(brut)).unwrap();
        assert_eq!(requete(&t.cle, true), Some(req(nom, commune)), "{brut}");
    }
    assert_eq!(
        requete("TELECOM IMAGINAIRE", false),
        Some(req("TELECOM IMAGINAIRE", None))
    );
    assert_eq!(requete("", true), None);
    assert_eq!(requete("A", true), None);
    assert_eq!(
        req("BOULANGERIE DUPAIN", Some("RENNES")).cle(),
        "BOULANGERIE DUPAIN|RENNES"
    );
    assert_eq!(req("TELECOM", None).cle(), "TELECOM|");
    assert_eq!(
        req("BOULANGERIE DUPAIN", Some("RENNES")).texte(),
        "BOULANGERIE DUPAIN RENNES"
    );
    let long = "COMMERCE ".repeat(20) + "RENNES";
    assert!(requete(&long, true).unwrap().nom.len() <= 60);
}

fn etab(commune: &str, naf: &str) -> Value {
    json!({"libelle_commune": commune, "activite_principale": naf, "siret": format!("123456789{:05}", commune.len()), "etat_administratif": "A"})
}

fn annuaire(q: &str) -> Value {
    let un = |r: Value| json!({ "results": [r], "total_results": 1 });
    match q {
        "BOULANGERIE DUPAIN RENNES" => un(json!({
            "nom_complet": "BOULANGERIE DUPAIN",
            "activite_principale": "10.71C",
            "siege": etab("BREST", "10.71C"),
            "matching_etablissements": [etab("RENNES", "10.71C")],
        })),
        "CINE ETOILE RENNES" => un(json!({
            "nom_complet": "CINEMA ETOILE (CINE ETOILE)",
            "siege": etab("RENNES", "59.14Z"),
        })),
        "EPICERIE DU COIN LORIENT" => un(json!({
            "nom_complet": "EPICERIE DU COIN",
            "siege": etab("LORIENT", "47.26Z"),
        })),
        "GARAGE DUPNEU VANNES" => un(json!({
            "nom_complet": "SARL DUPNEU",
            "siege": etab("NANTES", "45.20A"),
            "matching_etablissements": [
                {"libelle_commune": "VANNES", "activite_principale": "4520A", "liste_enseignes": ["GARAGE DUPNEU"]}
            ],
        })),
        "LIBRAIRIE DES PAGES QUIMPER" => un(json!({
            "nom_complet": "AUTRE LIBRAIRIE",
            "siege": etab("BREST", "47.61Z"),
        })),
        "TELECOM IMAGINAIRE" => un(json!({
            "nom_complet": "TELECOM IMAGINAIRE",
            "siege": etab("PARIS 8", "61.20Z"),
        })),
        "REGIE DES EAUX FICTIVES" => un(json!({
            "nom_complet": "REGIE DES EAUX FICTIVES",
            "siege": etab("VILLE FICTIVE", "36.00Z"),
        })),
        "MUTUELLE DU PHARE" => un(json!({
            "nom_complet": "MUTUELLE DU PHARE",
            "siege": etab("BREST", "65.12Z"),
        })),
        _ => json!({ "results": [], "total_results": 0 }),
    }
}

fn parametres(r: &Recue) -> Vec<(String, String)> {
    reqwest::Url::parse(&format!("http://x/?{}", r.query))
        .unwrap()
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect()
}

fn q_de(r: &Recue) -> String {
    parametres(r)
        .into_iter()
        .find(|(k, _)| k == "q")
        .map(|(_, v)| v)
        .unwrap_or_default()
}

async fn faux_annuaire() -> testutil::Faux {
    faux(|r| (200, annuaire(&q_de(r)).to_string().into_bytes())).await
}

#[test]
fn etablissement_choisi_dans_la_commune() {
    let e = choisir(
        &annuaire("BOULANGERIE DUPAIN RENNES"),
        &req("BOULANGERIE DUPAIN", Some("RENNES")),
    )
    .unwrap();
    assert_eq!(e.naf, "10.71C");
    assert_eq!(e.commune.as_deref(), Some("RENNES"));
    assert_eq!(e.nom.as_deref(), Some("BOULANGERIE DUPAIN"));
    let e = choisir(
        &annuaire("GARAGE DUPNEU VANNES"),
        &req("GARAGE DUPNEU", Some("VANNES")),
    )
    .unwrap();
    assert_eq!((e.naf.as_str(), e.siret), ("45.20A", None));
    let e = choisir(
        &annuaire("TELECOM IMAGINAIRE"),
        &req("TELECOM IMAGINAIRE", None),
    )
    .unwrap();
    assert_eq!(e.naf, "61.20Z");
    let ailleurs = choisir(
        &annuaire("BOULANGERIE DUPAIN RENNES"),
        &req("BOULANGERIE DUPAIN", Some("QUIMPER")),
    )
    .unwrap();
    assert_eq!(ailleurs.commune.as_deref(), Some("BREST"));
    assert_eq!(
        choisir(
            &annuaire("LIBRAIRIE DES PAGES QUIMPER"),
            &req("LIBRAIRIE DES PAGES", Some("QUIMPER"))
        ),
        None
    );
    let paris =
        json!({"results": [{"nom_complet": "BISTROT LUNE", "siege": etab("PARIS 11", "56.10A")}]});
    assert_eq!(
        choisir(&paris, &req("BISTROT LUNE", Some("PARIS")))
            .unwrap()
            .naf,
        "56.10A"
    );
    let ferme = json!({"results": [{"nom_complet": "BISTROT LUNE", "matching_etablissements": [
        {"libelle_commune": "RENNES", "activite_principale": "56.30Z", "etat_administratif": "F"},
        {"libelle_commune": "RENNES", "activite_principale": "56.10A", "etat_administratif": "A"}
    ]}]});
    assert_eq!(
        choisir(&ferme, &req("BISTROT LUNE", Some("RENNES")))
            .unwrap()
            .naf,
        "56.10A"
    );
    let autre_nom =
        json!({"results": [{"nom_complet": "TOUT AUTRE", "siege": etab("RENNES", "56.10A")}]});
    assert_eq!(
        choisir(&autre_nom, &req("BISTROT LUNE", Some("RENNES"))),
        None
    );
    for illisible in [
        json!({}),
        json!({"results": "x"}),
        json!({"results": [{"nom_complet": "BISTROT LUNE", "siege": {"libelle_commune": "RENNES"}}]}),
        json!({"results": [{"nom_complet": "BISTROT LUNE", "siege": {"libelle_commune": "RENNES", "activite_principale": 12}}]}),
        json!({"results": [null, 3, {"siege": null}]}),
    ] {
        assert_eq!(
            choisir(&illisible, &req("BISTROT LUNE", Some("RENNES"))),
            None
        );
    }
}

#[tokio::test]
async fn client_sirene_contre_un_faux_serveur() {
    let annuaire = faux_annuaire().await;
    let s = Sirene::new(&annuaire.url, Duration::from_secs(2), Duration::ZERO);
    let trouve = s
        .chercher(&req("BOULANGERIE DUPAIN", Some("RENNES")))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(trouve.naf, "10.71C");
    assert_eq!(s.chercher(&req("INCONNU", Some("RENNES"))).await, Ok(None));
    let r = &annuaire.requetes()[0];
    assert_eq!(r.methode, "GET");
    let mut cles: Vec<String> = parametres(r).into_iter().map(|(k, _)| k).collect();
    cles.sort();
    assert_eq!(cles, ["page", "per_page", "q"]);
    assert_eq!(q_de(r), "BOULANGERIE DUPAIN RENNES");
    assert_eq!(r.entete("authorization"), "");
    assert_eq!(r.entete("cookie"), "");

    let limite = faux(|_| (429, b"{}".to_vec())).await;
    let s = Sirene::new(&limite.url, Duration::from_secs(2), Duration::ZERO);
    assert_eq!(s.chercher(&req("X Y", None)).await, Err(Echec::Limite));
    let panne = faux(|_| (503, Vec::new())).await;
    let s = Sirene::new(&panne.url, Duration::from_secs(2), Duration::ZERO);
    assert_eq!(
        s.chercher(&req("X Y", None)).await,
        Err(Echec::Indisponible)
    );
    let illisible = faux(|_| (200, b"<html>".to_vec())).await;
    let s = Sirene::new(&illisible.url, Duration::from_secs(2), Duration::ZERO);
    assert_eq!(
        s.chercher(&req("X Y", None)).await,
        Err(Echec::Indisponible)
    );
    let absent = faux(|_| (404, Vec::new())).await;
    let s = Sirene::new(&absent.url, Duration::from_secs(2), Duration::ZERO);
    assert_eq!(s.chercher(&req("X Y", None)).await, Ok(None));
    let s = Sirene::new(
        "http://127.0.0.1:1/search",
        Duration::from_secs(2),
        Duration::ZERO,
    );
    assert_eq!(
        s.chercher(&req("X Y", None)).await,
        Err(Echec::Indisponible)
    );
}

#[tokio::test]
async fn delai_depasse_et_cadence() {
    let muet = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/search", muet.local_addr().unwrap());
    let garde = tokio::spawn(async move {
        let mut ouvertes = Vec::new();
        while let Ok((socket, _)) = muet.accept().await {
            ouvertes.push(socket);
        }
    });
    let s = Sirene::new(&url, Duration::from_millis(300), Duration::ZERO);
    let debut = std::time::Instant::now();
    assert_eq!(
        s.chercher(&req("X Y", None)).await,
        Err(Echec::Indisponible)
    );
    assert!(
        debut.elapsed() < Duration::from_secs(2),
        "{:?}",
        debut.elapsed()
    );
    garde.abort();

    let annuaire = faux_annuaire().await;
    let s = Sirene::new(
        &annuaire.url,
        Duration::from_secs(2),
        Duration::from_millis(100),
    );
    let debut = std::time::Instant::now();
    for _ in 0..4 {
        s.chercher(&req("X Y", None)).await.unwrap();
    }
    assert!(
        debut.elapsed() >= Duration::from_millis(300),
        "{:?}",
        debut.elapsed()
    );
    assert_eq!(sirene::INTERVALLE, Duration::from_millis(200));
    assert_eq!(sirene::DELAI, Duration::from_secs(3));
}

#[test]
fn nom_colle_et_siege_de_groupe() {
    let colle = json!({"results": [{"nom_complet": "PAINPANTE",
        "matching_etablissements": [etab("BREST", "10.71C")], "siege": etab("BREST", "10.71C")}]});
    assert_eq!(
        choisir(&colle, &req("PAIN PANTE", Some("BREST")))
            .unwrap()
            .naf,
        "10.71C"
    );
    let groupe = json!({"results": [{"nom_complet": "BURGER FICTIF FRANCE",
        "matching_etablissements": [etab("LANNION", "70.10Z"), etab("LANNION", "56.10C")],
        "siege": etab("PARIS", "70.10Z")}]});
    assert_eq!(
        choisir(&groupe, &req("BURGER FICTIF", Some("LANNION")))
            .unwrap()
            .naf,
        "56.10C"
    );
    let seul_siege = json!({"results": [
        {"nom_complet": "BURGER FICTIF FRANCE", "siege": etab("PARIS", "70.10Z")},
        {"nom_complet": "BURGER FICTIF LANNION", "matching_etablissements": [etab("LANNION", "56.10C")]}
    ]});
    assert_eq!(
        choisir(&seul_siege, &req("BURGER FICTIF", Some("LANNION")))
            .unwrap()
            .naf,
        "56.10C"
    );
    assert_eq!(
        req("PAIN PANTE", Some("BREST")).textes(),
        ["PAIN PANTE BREST", "PAINPANTE BREST", "PAIN PANTE"]
    );
    assert_eq!(req("TELECOM", None).textes(), ["TELECOM"]);
}

#[test]
fn sirene_desactivee() {
    assert_eq!(Config::pour_tests("postgres://t").sirene_url, None);
}

async fn env_sirene(url: &str) -> Option<Env> {
    let (base, bd) = postgres().await?;
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&bd)
        .await
        .unwrap();
    crate::MIGRATIONS.run(&pool).await.unwrap();
    crate::chiffrement::migrer(&pool, &crate::testutil::coffre())
        .await
        .unwrap();
    let droits = droits_par_defaut();
    let gateway = faux_gateway().await;
    let aegis = faux_aegis(droits.clone()).await;
    let mut cfg = Config::pour_tests(&bd);
    cfg.gateway_url = gateway.url.clone();
    cfg.aegis = Some((aegis.url.clone(), "jeton-aegis".into()));
    cfg.sirene_url = Some(url.to_string());
    let state = AppState::new(cfg, pool);
    Some(Env {
        _base: base,
        app: routes::routeur(state.clone()),
        state,
        droits,
        gateway,
        aegis,
    })
}

fn trois_pages() -> Vec<u8> {
    pdf(&pages(TROIS_PAGES), "a")
}

fn passage_annee() -> Vec<u8> {
    pdf(&pages(PASSAGE_ANNEE), "a")
}

async fn id_par_libelle(e: &Env, sub: &str, libelle: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT id FROM operations WHERE sub = $1 AND libelle = $2 ORDER BY id LIMIT 1",
    )
    .bind(sub)
    .bind(libelle)
    .fetch_one(e.state.pool())
    .await
    .unwrap()
}

async fn classee(e: &Env, id: i64) -> (Option<String>, Option<String>) {
    sqlx::query_as("SELECT categorie, origine FROM operations WHERE id = $1")
        .bind(id)
        .fetch_one(e.state.pool())
        .await
        .unwrap()
}

fn c(cat: &str, origine: &str) -> (Option<String>, Option<String>) {
    (Some(cat.to_string()), Some(origine.to_string()))
}

const AUCUNE: (Option<String>, Option<String>) = (None, None);

async fn classer(e: &Env, sub: &str) {
    let mut tx = e.state.pool().begin().await.unwrap();
    crate::personnes::verrouiller(&mut tx, sub).await.unwrap();
    classement::classer_personne(&mut tx, &crate::testutil::coffre(), sub)
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

async fn questions(e: &Env, sub: &str) -> i64 {
    questions::nombre(e.state.pool(), sub).await.unwrap()
}

async fn instantane(e: &Env, sub: &str) -> Vec<(i64, Option<String>, Option<String>, String)> {
    sqlx::query_as(
        "SELECT id, categorie, origine, xmin::text FROM operations WHERE sub = $1 ORDER BY id",
    )
    .bind(sub)
    .fetch_all(e.state.pool())
    .await
    .unwrap()
}

#[tokio::test]
async fn regles_de_type_a_l_import_idempotentes_et_manuelle_jamais_ecrasee() {
    let Some(e) = env().await else { return };
    let r = e
        .importer("alice", &[("a.pdf", &trois_pages())])
        .await
        .json();
    assert_eq!(r["questions"], 12);
    let salaire = id_par_libelle(&e, "sub-alice", "VIR ATELIER DES LUTINS SARL").await;
    let pret = id_par_libelle(&e, "sub-alice", "ECH PRET 0000AB00000001").await;
    let cotisation = id_par_libelle(&e, "sub-alice", "F COTISATION OFFRE FICTIVE 02/25").await;
    let telecom = id_par_libelle(&e, "sub-alice", "PRLV SEPA TELECOM IMAGINAIRE SA").await;
    assert_eq!(classee(&e, salaire).await, c("revenus", "type"));
    assert_eq!(classee(&e, pret).await, c("logement", "type"));
    assert_eq!(classee(&e, cotisation).await, c("impots_banque", "type"));
    assert_eq!(classee(&e, telecom).await, AUCUNE);

    let avant = instantane(&e, "sub-alice").await;
    classer(&e, "sub-alice").await;
    classer(&e, "sub-alice").await;
    assert_eq!(instantane(&e, "sub-alice").await, avant);

    sqlx::query(
        "UPDATE operations SET categorie = 'divers', origine = 'manuelle' WHERE id = ANY($1)",
    )
    .bind(vec![salaire, telecom])
    .execute(e.state.pool())
    .await
    .unwrap();
    sqlx::query(
        "UPDATE commercants SET categorie = 'abonnements', naf = '61.20Z'
         WHERE id IN (SELECT commercant_id FROM operations WHERE id = ANY($1))",
    )
    .bind(vec![salaire, telecom])
    .execute(e.state.pool())
    .await
    .unwrap();
    classer(&e, "sub-alice").await;
    assert_eq!(classee(&e, salaire).await, c("divers", "manuelle"));
    assert_eq!(classee(&e, telecom).await, c("divers", "manuelle"));
    let avant = instantane(&e, "sub-alice").await;
    classer(&e, "sub-alice").await;
    assert_eq!(instantane(&e, "sub-alice").await, avant);

    sqlx::query(
        "INSERT INTO comptes (sub, banque, iban_chiffre, iban_empreinte, numero, epargne) VALUES ('sub-alice', 'cmb', $1, $2, '99998888777', true)",
    )
    .bind(e.state.coffre().chiffrer("FR7612345678900199998888777"))
    .bind(e.state.coffre().empreinte("FR7612345678900199998888777"))
    .execute(e.state.pool())
    .await
    .unwrap();
    let bernard = id_par_libelle(&e, "sub-alice", "VIR INST vers BERNARD PAUL").await;
    sqlx::query(
        "UPDATE operations SET details = ARRAY['FR76 1234 5678 9001 9999 8888 777'] WHERE id = $1",
    )
    .bind(bernard)
    .execute(e.state.pool())
    .await
    .unwrap();
    classer(&e, "sub-alice").await;
    assert_eq!(classee(&e, bernard).await, c("epargne", "type"));
}

#[tokio::test]
async fn sirene_classe_apres_l_import_cache_commun_corrections_cloisonnees() {
    let annuaire = faux_annuaire().await;
    let Some(e) = env_sirene(&annuaire.url).await else {
        return;
    };
    let r = e
        .importer("alice", &[("a.pdf", &trois_pages())])
        .await
        .json();
    assert_eq!(r["questions"], 12);
    assert_eq!(annuaire.appels(), 0);
    let s = e.state.sirene().unwrap();
    let bilan = sirene::resoudre(e.state.pool(), e.state.coffre(), s)
        .await
        .unwrap();
    assert_eq!(
        bilan,
        sirene::Bilan {
            requetes: 9,
            trouves: 7,
            non_trouves: 2,
            echecs: 0,
            limite: false,
            personnes: 1,
        }
    );
    let mut envoyees: Vec<String> = annuaire.requetes().iter().map(q_de).collect();
    envoyees.sort();
    assert_eq!(
        envoyees,
        [
            "BOULANGERIE DUPAIN RENNES",
            "CINE ETOILE RENNES",
            "EPICERIE DU COIN LORIENT",
            "GARAGE DUPNEU VANNES",
            "JEUX EN LIGNE FICTIFS",
            "JEUX EN LIGNE FICTIFS FICTIVILLE",
            "JEUXENLIGNEFICTIFS FICTIVILLE",
            "LIBRAIRIE DES PAGES",
            "LIBRAIRIE DES PAGES QUIMPER",
            "LIBRAIRIEDESPAGES QUIMPER",
            "MUTUELLE DU PHARE",
            "REGIE DES EAUX FICTIVES",
            "TELECOM IMAGINAIRE",
        ]
    );
    for r in annuaire.requetes() {
        let q = q_de(&r);
        assert!(
            !q.contains("LEGRAND") && !q.contains("BERNARD") && !q.contains("DURAND"),
            "{q}"
        );
        assert!(!q.chars().any(|c| c.is_ascii_digit()), "{q}");
    }
    let boulangerie =
        id_par_libelle(&e, "sub-alice", "CARTE 08/02 BOULANGERIE DUPAIN RENNES").await;
    let cine = id_par_libelle(&e, "sub-alice", "CARTE 15/02 CINE ETOILE 35 RENNES").await;
    let garage = id_par_libelle(&e, "sub-alice", "CARTE 01/03 GARAGE DUPNEU VANNES").await;
    let epicerie = id_par_libelle(&e, "sub-alice", "CARTE 05/03 EPICERIE DU COIN LORIENT").await;
    let telecom = id_par_libelle(&e, "sub-alice", "PRLV SEPA TELECOM IMAGINAIRE SA").await;
    let eaux = id_par_libelle(&e, "sub-alice", "PRLV SEPA REGIE DES EAUX FICTIVES").await;
    let mutuelle = id_par_libelle(&e, "sub-alice", "PRLV SEPA MUTUELLE DU PHARE").await;
    assert_eq!(classee(&e, boulangerie).await, c("courses", "sirene"));
    assert_eq!(classee(&e, cine).await, c("loisirs", "sirene"));
    assert_eq!(classee(&e, garage).await, c("transport", "sirene"));
    assert_eq!(classee(&e, telecom).await, c("abonnements", "sirene"));
    assert_eq!(classee(&e, eaux).await, c("logement", "sirene"));
    assert_eq!(classee(&e, mutuelle).await, c("impots_banque", "sirene"));
    assert_eq!(classee(&e, epicerie).await, AUCUNE);
    assert_eq!(questions(&e, "sub-alice").await, 6);

    let q = e.get("alice", "/questions").await.json();
    let groupe = |nom: &str| {
        q["questions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["merchant_name"] == nom)
            .cloned()
            .unwrap_or(Value::Null)
    };
    let epi = groupe("Epicerie du Coin Lorient");
    assert_eq!(
        (&epi["reason"], &epi["suggestion"], &epi["count"]),
        (&json!("naf_ambigu"), &json!("divers"), &json!(1))
    );
    assert_eq!(epi["operations"][0]["amount"], 500);
    let jeux = groupe("Jeux En Ligne Fictifs Fictiville");
    assert_eq!(
        (&jeux["reason"], &jeux["suggestion"], &jeux["count"]),
        (&json!("introuvable"), &Value::Null, &json!(2))
    );
    assert_eq!(q["total"], 6);

    let cache: i64 = sqlx::query_scalar("SELECT count(*) FROM sirene_cache")
        .fetch_one(e.state.pool())
        .await
        .unwrap();
    assert_eq!(cache, 9);

    let r = e
        .importer("bruno", &[("a.pdf", &trois_pages())])
        .await
        .json();
    assert_eq!(r["questions"], 6);
    let bilan = sirene::resoudre(e.state.pool(), e.state.coffre(), s)
        .await
        .unwrap();
    assert_eq!((bilan.requetes, bilan.personnes), (0, 0));
    assert_eq!(annuaire.appels(), 13);
    let boulangerie_b =
        id_par_libelle(&e, "sub-bruno", "CARTE 08/02 BOULANGERIE DUPAIN RENNES").await;
    assert_eq!(classee(&e, boulangerie_b).await, c("courses", "sirene"));

    let r = e
        .envoyer(
            "alice",
            "PUT",
            &format!("/operations/{boulangerie}/category"),
            &json!({"category": "restaurants", "scope": "merchant"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(
        classee(&e, boulangerie).await,
        c("restaurants", "commercant")
    );
    assert_eq!(classee(&e, boulangerie_b).await, c("courses", "sirene"));
    let r = e
        .envoyer(
            "bruno",
            "PUT",
            &format!("/operations/{boulangerie}/category"),
            &json!({"category": "divers"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);

    sqlx::query("UPDATE sirene_cache SET cherche_le = now() - interval '31 days' WHERE NOT trouve")
        .execute(e.state.pool())
        .await
        .unwrap();
    let bilan = sirene::resoudre(e.state.pool(), e.state.coffre(), s)
        .await
        .unwrap();
    assert_eq!((bilan.requetes, bilan.non_trouves), (2, 2));
    sqlx::query("UPDATE sirene_cache SET cherche_le = now() - interval '29 days' WHERE NOT trouve")
        .execute(e.state.pool())
        .await
        .unwrap();
    assert_eq!(
        sirene::resoudre(e.state.pool(), e.state.coffre(), s)
            .await
            .unwrap()
            .requetes,
        0
    );
}

#[tokio::test]
async fn sirene_en_echec_ne_bloque_rien_et_sera_retentee() {
    let limite = faux(|_| (429, b"{}".to_vec())).await;
    let Some(e) = env_sirene(&limite.url).await else {
        return;
    };
    let r = e.importer("alice", &[("a.pdf", &trois_pages())]).await;
    assert_eq!(r.statut, StatusCode::OK);
    assert_eq!(r.json()["results"][0]["status"], "imported");
    let s = e.state.sirene().unwrap();
    let bilan = sirene::resoudre(e.state.pool(), e.state.coffre(), s)
        .await
        .unwrap();
    assert!(bilan.limite);
    assert_eq!(bilan.requetes, 1);
    assert_eq!(limite.appels(), 1);
    let panne = faux(|_| (500, Vec::new())).await;
    let s = Sirene::new(&panne.url, Duration::from_secs(1), Duration::ZERO);
    let bilan = sirene::resoudre(e.state.pool(), e.state.coffre(), &s)
        .await
        .unwrap();
    assert_eq!((bilan.requetes, bilan.echecs, bilan.limite), (9, 9, false));
    let cache: i64 = sqlx::query_scalar("SELECT count(*) FROM sirene_cache")
        .fetch_one(e.state.pool())
        .await
        .unwrap();
    assert_eq!(cache, 0);
    assert_eq!(questions(&e, "sub-alice").await, 12);
    let annuaire = faux_annuaire().await;
    let s = Sirene::new(&annuaire.url, Duration::from_secs(1), Duration::ZERO);
    assert_eq!(
        sirene::resoudre(e.state.pool(), e.state.coffre(), &s)
            .await
            .unwrap()
            .trouves,
        7
    );
    assert_eq!(questions(&e, "sub-alice").await, 6);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tache_de_fond_reveillee_par_l_import() {
    let annuaire = faux_annuaire().await;
    let Some(e) = env_sirene(&annuaire.url).await else {
        return;
    };
    e.state.demarrer_taches();
    e.importer("alice", &[("a.pdf", &trois_pages())]).await;
    let mut restantes = 12;
    for _ in 0..100 {
        restantes = questions(&e, "sub-alice").await;
        if restantes == 6 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(restantes, 6);
}

#[tokio::test]
async fn questions_reponses_et_corrections() {
    let Some(e) = env().await else { return };
    e.importer("alice", &[("a.pdf", &trois_pages())]).await;
    let jeux: Vec<i64> = sqlx::query_scalar(
        "SELECT id FROM operations WHERE sub = 'sub-alice' AND libelle LIKE '%Jeux En Ligne%' ORDER BY id",
    )
    .fetch_all(e.state.pool())
    .await
    .unwrap();
    assert_eq!(jeux.len(), 2);
    let durand = id_par_libelle(&e, "sub-alice", "VIR INST DURAND LOUISE").await;
    sqlx::query("UPDATE operations SET commercant_id = NULL WHERE id = $1")
        .bind(durand)
        .execute(e.state.pool())
        .await
        .unwrap();

    let q = e.get("alice", "/questions").await;
    assert_eq!(q.statut, StatusCode::OK);
    let q = q.json();
    assert_eq!(q["total"], 12);
    let groupes = q["questions"].as_array().unwrap();
    assert_eq!(groupes.len(), 11);
    let sans: Vec<&Value> = groupes
        .iter()
        .filter(|g| g["reason"] == "sans_commercant")
        .collect();
    assert_eq!(sans.len(), 1);
    assert_eq!(sans[0]["merchant_id"], Value::Null);
    assert_eq!(sans[0]["operations"][0]["id"], durand);
    assert_eq!(
        sans[0]["operations"][0],
        json!({"id": durand, "date": "2025-02-10", "amount": 1240, "direction": "credit", "type": "virement_instantane", "label": "VIR INST DURAND LOUISE"})
    );
    let jeux_groupe = groupes.iter().find(|g| g["count"] == 2).unwrap();
    assert_eq!(jeux_groupe["reason"], "introuvable");
    assert_eq!(jeux_groupe["operations"][0]["id"], jeux[0]);
    assert!(
        e.get("bruno", "/questions").await.json()["questions"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    let r = e
        .envoyer(
            "alice",
            "POST",
            &format!("/questions/{}", jeux[0]),
            &json!({"category": "loisirs", "scope": "merchant"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(r.json()["questions"], 10);
    assert_eq!(r.json()["operation"]["category"], "loisirs");
    assert_eq!(r.json()["operation"]["category_source"], "commercant");
    assert_eq!(classee(&e, jeux[1]).await, c("loisirs", "commercant"));

    let telecom = id_par_libelle(&e, "sub-alice", "PRLV SEPA TELECOM IMAGINAIRE SA").await;
    let r = e
        .envoyer(
            "alice",
            "POST",
            &format!("/questions/{telecom}"),
            &json!({"category": "abonnements"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(classee(&e, telecom).await, c("abonnements", "manuelle"));
    assert_eq!(r.json()["questions"], 9);

    let r = e
        .envoyer(
            "alice",
            "PUT",
            &format!("/operations/{}/category", jeux[1]),
            &json!({"category": "shopping", "scope": "operation"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK);
    assert_eq!(classee(&e, jeux[1]).await, c("shopping", "manuelle"));
    assert_eq!(r.json()["before"]["category"], "loisirs");
    assert_eq!(r.json()["before"]["category_source"], "commercant");
    assert_eq!(r.json()["before"]["merchant_category"], "loisirs");
    assert_eq!(classee(&e, jeux[0]).await, c("loisirs", "commercant"));
    let r = e
        .envoyer(
            "alice",
            "PUT",
            &format!("/operations/{}/category", jeux[1]),
            &json!({"category": null}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK);
    assert_eq!(classee(&e, jeux[1]).await, c("loisirs", "commercant"));
    let r = e
        .envoyer(
            "alice",
            "PUT",
            &format!("/operations/{}/category", jeux[1]),
            &json!({"category": null, "scope": "merchant"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK);
    assert_eq!(classee(&e, jeux[0]).await, AUCUNE);
    assert_eq!(classee(&e, jeux[1]).await, AUCUNE);
    assert_eq!(r.json()["questions"], 11);

    let salaire = id_par_libelle(&e, "sub-alice", "VIR ATELIER DES LUTINS SARL").await;
    e.envoyer(
        "alice",
        "PUT",
        &format!("/operations/{salaire}/category"),
        &json!({"category": "divers"}),
    )
    .await;
    assert_eq!(classee(&e, salaire).await, c("divers", "manuelle"));
    e.envoyer(
        "alice",
        "PUT",
        &format!("/operations/{salaire}/category"),
        &json!({"category": null}),
    )
    .await;
    assert_eq!(classee(&e, salaire).await, c("revenus", "type"));

    for (methode, chemin, corps) in [
        (
            "POST",
            format!("/questions/{telecom}"),
            json!({"category": "inconnue"}),
        ),
        (
            "POST",
            format!("/questions/{telecom}"),
            json!({"category": null}),
        ),
        (
            "POST",
            format!("/questions/{telecom}"),
            json!({"scope": "merchant"}),
        ),
        (
            "POST",
            format!("/questions/{telecom}"),
            json!({"category": "sante", "scope": "tout"}),
        ),
        (
            "POST",
            format!("/questions/{telecom}"),
            json!({"category": "sante", "id": 3}),
        ),
        (
            "POST",
            format!("/questions/{durand}"),
            json!({"category": "sante", "scope": "merchant"}),
        ),
        ("PUT", format!("/operations/{telecom}/category"), json!({})),
        ("PUT", format!("/operations/{telecom}/category"), json!([1])),
    ] {
        let r = e.envoyer("alice", methode, &chemin, &corps).await;
        assert_eq!(
            r.statut,
            StatusCode::BAD_REQUEST,
            "{methode} {chemin} {corps}"
        );
    }
    for (methode, chemin) in [
        ("POST", format!("/questions/{telecom}")),
        ("PUT", format!("/operations/{telecom}/category")),
        ("POST", "/questions/999999999".to_string()),
        ("PUT", "/operations/abc/category".to_string()),
    ] {
        let r = e
            .envoyer("bruno", methode, &chemin, &json!({"category": "sante"}))
            .await;
        assert_eq!(r.statut, StatusCode::NOT_FOUND, "{methode} {chemin}");
    }
    assert_eq!(classee(&e, telecom).await, c("abonnements", "manuelle"));
}

#[tokio::test]
async fn commercant_ambigu_ou_corrige_par_la_personne() {
    let Some(e) = env().await else { return };
    e.importer("alice", &[("a.pdf", &trois_pages())]).await;
    let boulangerie =
        id_par_libelle(&e, "sub-alice", "CARTE 08/02 BOULANGERIE DUPAIN RENNES").await;
    let m: i64 = sqlx::query_scalar("SELECT commercant_id FROM operations WHERE id = $1")
        .bind(boulangerie)
        .fetch_one(e.state.pool())
        .await
        .unwrap();
    let chemin = format!("/merchants/{m}");
    let r = e
        .envoyer("alice", "PATCH", &chemin, &json!({"category": "courses"}))
        .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte());
    assert_eq!(
        r.json()["merchant"],
        json!({"id": m, "name": "Boulangerie Dupain Rennes", "category": "courses", "ambiguous": false, "suggestion": null, "naf": null, "operations": 1})
    );
    assert_eq!(r.json()["questions"], 11);
    assert_eq!(classee(&e, boulangerie).await, c("courses", "commercant"));

    let r = e
        .envoyer("alice", "PATCH", &chemin, &json!({"ambiguous": true}))
        .await;
    assert_eq!(r.statut, StatusCode::OK);
    assert_eq!(r.json()["merchant"]["ambiguous"], true);
    assert_eq!(classee(&e, boulangerie).await, c("courses", "commercant"));
    let r = e
        .importer("alice", &[("b.pdf", &passage_annee())])
        .await
        .json();
    let nouvelle = id_par_libelle(&e, "sub-alice", "CARTE 08/12 BOULANGERIE DUPAIN RENNES").await;
    assert_eq!(classee(&e, nouvelle).await, AUCUNE);
    let q = e.get("alice", "/questions").await.json();
    let g = q["questions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["merchant_id"] == m)
        .unwrap()
        .clone();
    assert_eq!(
        (&g["reason"], &g["suggestion"], &g["count"]),
        (&json!("ambigu"), &json!("courses"), &json!(1))
    );
    assert_eq!(q["total"], r["questions"]);

    let r = e
        .envoyer(
            "alice",
            "POST",
            &format!("/questions/{nouvelle}"),
            &json!({"category": "restaurants"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK);
    assert_eq!(classee(&e, nouvelle).await, c("restaurants", "manuelle"));
    let r = e
        .envoyer("alice", "PATCH", &chemin, &json!({"ambiguous": false}))
        .await;
    assert_eq!(r.statut, StatusCode::OK);
    assert_eq!(classee(&e, nouvelle).await, c("restaurants", "manuelle"));
    e.envoyer(
        "alice",
        "PUT",
        &format!("/operations/{nouvelle}/category"),
        &json!({"category": null}),
    )
    .await;
    assert_eq!(classee(&e, nouvelle).await, c("courses", "commercant"));

    e.envoyer("alice", "PATCH", &chemin, &json!({"ambiguous": true}))
        .await;
    let r = e
        .envoyer(
            "alice",
            "POST",
            &format!("/questions/{nouvelle}"),
            &json!({"category": "sante", "scope": "merchant"}),
        )
        .await;
    assert_eq!(r.statut, StatusCode::OK);
    let reglage: (Option<String>, bool) =
        sqlx::query_as("SELECT categorie, ambigu FROM commercants WHERE id = $1")
            .bind(m)
            .fetch_one(e.state.pool())
            .await
            .unwrap();
    assert_eq!(reglage, (Some("sante".to_string()), false));
    assert_eq!(classee(&e, boulangerie).await, c("sante", "commercant"));
    assert_eq!(classee(&e, nouvelle).await, c("sante", "commercant"));

    let r = e
        .envoyer("alice", "PATCH", &chemin, &json!({"category": null}))
        .await;
    assert_eq!(r.statut, StatusCode::OK);
    assert_eq!(r.json()["merchant"]["category"], Value::Null);
    assert_eq!(classee(&e, boulangerie).await, AUCUNE);

    for corps in [
        json!({}),
        json!({"category": "x"}),
        json!({"ambiguous": "oui"}),
        json!({"nom": "x"}),
    ] {
        let r = e.envoyer("alice", "PATCH", &chemin, &corps).await;
        assert_eq!(r.statut, StatusCode::BAD_REQUEST, "{corps}");
    }
    for qui_chemin in [
        ("bruno", chemin.clone()),
        ("alice", "/merchants/999999999".to_string()),
        ("alice", "/merchants/x".to_string()),
    ] {
        let r = e
            .envoyer(
                qui_chemin.0,
                "PATCH",
                &qui_chemin.1,
                &json!({"ambiguous": true}),
            )
            .await;
        assert_eq!(r.statut, StatusCode::NOT_FOUND, "{qui_chemin:?}");
    }
    let ambigu: bool = sqlx::query_scalar("SELECT ambigu FROM commercants WHERE id = $1")
        .bind(m)
        .fetch_one(e.state.pool())
        .await
        .unwrap();
    assert!(!ambigu);
}
