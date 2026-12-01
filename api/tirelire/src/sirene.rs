use std::{
    collections::{BTreeMap, BTreeSet},
    time::{Duration, Instant},
};

use serde_json::Value;
use sqlx::{PgConnection, PgPool};
use tokio::sync::Mutex;

use crate::{chiffrement::Coffre, classement, naf, normalisation, personnes};

pub const URL_PUBLIQUE: &str = "https://recherche-entreprises.api.gouv.fr/search";
pub const DELAI: Duration = Duration::from_secs(3);
pub const INTERVALLE: Duration = Duration::from_millis(200);
pub const NON_TROUVE_RETENTE: i32 = 30;
pub const REQUETES_PAR_PASSE: usize = 300;
pub const PERIODE: Duration = Duration::from_secs(600);
const NOM_MAX: usize = 60;

const LIAISONS: [&str; 10] = [
    "SUR", "SOUS", "EN", "ET", "DE", "DU", "DES", "D", "AUX", "AU",
];
const ARTICLES: [&str; 8] = ["LE", "LA", "LES", "L", "ST", "STE", "SAINT", "SAINTE"];
const SANS_COMMUNE: [&str; 3] = ["CEDEX", "FRANCE", "FRA"];
const VIDES: [&str; 12] = [
    "DES", "DU", "DE", "LES", "LA", "LE", "AUX", "AU", "ET", "SUR", "SOUS", "THE",
];

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Requete {
    pub nom: String,
    pub commune: Option<String>,
}

impl Requete {
    pub fn cle(&self) -> String {
        format!(
            "{}|{}",
            self.nom,
            self.commune.as_deref().unwrap_or_default()
        )
    }

    pub fn texte(&self) -> String {
        match &self.commune {
            Some(c) => format!("{} {c}", self.nom),
            None => self.nom.clone(),
        }
    }

    pub fn textes(&self) -> Vec<String> {
        let mut textes = vec![self.texte()];
        let colle = self.nom.replace(' ', "");
        if colle != self.nom {
            textes.push(match &self.commune {
                Some(c) => format!("{colle} {c}"),
                None => colle,
            });
        }
        if self.commune.is_some() {
            textes.push(self.nom.clone());
        }
        textes.dedup();
        textes
    }
}

fn borne(mots: &[&str]) -> String {
    let mut nom = String::new();
    for m in mots {
        if nom.len() + m.len() + 1 > NOM_MAX {
            break;
        }
        if !nom.is_empty() {
            nom.push(' ');
        }
        nom.push_str(m);
    }
    nom
}

pub fn requete(cle: &str, carte: bool) -> Option<Requete> {
    let texte = normalisation::texte(cle);
    let mut mots: Vec<&str> = texte.split(' ').filter(|m| !m.is_empty()).collect();
    while mots.len() > 1 && mots.last().is_some_and(|m| SANS_COMMUNE.contains(m)) {
        mots.pop();
    }
    let utile = |m: &&str| m.chars().count() >= 2;
    if !mots.iter().any(utile) {
        return None;
    }
    if !carte || mots.len() < 2 {
        return Some(Requete {
            nom: borne(&mots),
            commune: None,
        });
    }
    let mut debut = mots.len() - 1;
    while debut >= 2 {
        let avant = mots[debut - 1];
        if LIAISONS.contains(&avant) && debut >= 3 {
            debut -= 2;
        } else if ARTICLES.contains(&avant) {
            debut -= 1;
        } else {
            break;
        }
    }
    let commune = mots[debut..].join(" ");
    let commune = commune_normalisee(&commune);
    Some(Requete {
        nom: borne(&mots[..debut]),
        commune: (!commune.is_empty()).then_some(commune),
    })
}

pub fn commune_normalisee(commune: &str) -> String {
    normalisation::texte(commune)
        .split(' ')
        .map(|m| match m {
            "ST" => "SAINT",
            "STE" => "SAINTE",
            m => m,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn meme_commune(lue: &str, cherchee: &str) -> bool {
    let lue = commune_normalisee(lue);
    !cherchee.is_empty() && (lue == cherchee || lue.starts_with(&format!("{cherchee} ")))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Etablissement {
    pub siret: Option<String>,
    pub nom: Option<String>,
    pub naf: String,
    pub commune: Option<String>,
}

fn texte_de(v: &Value, cle: &str) -> Option<String> {
    v.get(cle)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn noms(resultat: &Value, etablissements: &[&Value]) -> String {
    let mut tous = Vec::new();
    for cle in ["nom_complet", "nom_raison_sociale", "sigle"] {
        tous.extend(texte_de(resultat, cle));
    }
    for e in etablissements {
        tous.extend(texte_de(e, "nom_commercial"));
        if let Some(liste) = e.get("liste_enseignes").and_then(Value::as_array) {
            tous.extend(liste.iter().filter_map(Value::as_str).map(str::to_string));
        }
    }
    normalisation::texte(&tous.join(" "))
}

fn significatifs(nom: &str) -> Vec<&str> {
    nom.split(' ')
        .filter(|m| m.chars().count() >= 3 && !VIDES.contains(m))
        .collect()
}

fn etablissement(resultat: &Value, e: &Value) -> Option<Etablissement> {
    let code = texte_de(e, "activite_principale")
        .and_then(|c| naf::normaliser(&c))
        .or_else(|| texte_de(resultat, "activite_principale").and_then(|c| naf::normaliser(&c)))?;
    Some(Etablissement {
        siret: texte_de(e, "siret"),
        nom: texte_de(resultat, "nom_complet"),
        naf: code,
        commune: texte_de(e, "libelle_commune"),
    })
}

const SIEGE_DE_GROUPE: &str = "70.10Z";

fn meilleur(res: &Value, etablissements: &[&&Value]) -> Option<Etablissement> {
    let ouvert = |e: &&Value| texte_de(e, "etat_administratif").as_deref() != Some("F");
    let lus: Vec<(bool, Etablissement)> = etablissements
        .iter()
        .filter_map(|e| etablissement(res, e).map(|x| (ouvert(e), x)))
        .collect();
    let rang = |(o, x): &(bool, Etablissement)| (x.naf == SIEGE_DE_GROUPE, !o);
    lus.into_iter().min_by_key(rang).map(|(_, x)| x)
}

pub fn choisir(reponse: &Value, r: &Requete) -> Option<Etablissement> {
    let resultats = reponse.get("results").and_then(Value::as_array)?;
    let mots = significatifs(&r.nom);
    let nom_colle = normalisation::texte(&r.nom).replace(' ', "");
    let mut repli: Option<Etablissement> = None;
    for res in resultats {
        let mut etablissements: Vec<&Value> = res
            .get("matching_etablissements")
            .and_then(Value::as_array)
            .map(|v| v.iter().collect())
            .unwrap_or_default();
        if let Some(siege) = res.get("siege").filter(|s| s.is_object()) {
            etablissements.push(siege);
        }
        let connus = noms(res, &etablissements);
        let connus_colles = connus.replace(' ', "");
        let colle = nom_colle.chars().count() >= 5 && connus_colles.contains(&nom_colle);
        let correspond = |m: &&str| {
            normalisation::contient(&connus, m)
                || (m.chars().count() >= 4 && connus_colles.contains(*m))
        };
        let un = colle || mots.iter().any(correspond);
        let tous = colle || (!mots.is_empty() && mots.iter().all(correspond));
        if !un {
            continue;
        }
        let choisi = match &r.commune {
            Some(c) => {
                let dans_la_commune: Vec<&&Value> = etablissements
                    .iter()
                    .filter(|e| texte_de(e, "libelle_commune").is_some_and(|l| meme_commune(&l, c)))
                    .collect();
                meilleur(res, &dans_la_commune)
            }
            None => meilleur(res, &etablissements.iter().collect::<Vec<_>>()),
        };
        if let Some(e) = choisi {
            if e.naf != SIEGE_DE_GROUPE {
                return Some(e);
            }
            if repli.is_none() {
                repli = Some(e);
            }
            continue;
        }
        if tous && let Some(siege) = res.get("siege").and_then(|s| etablissement(res, s)) {
            let mieux = repli
                .as_ref()
                .is_none_or(|x| x.naf == SIEGE_DE_GROUPE && siege.naf != SIEGE_DE_GROUPE);
            if mieux {
                repli = Some(siege);
            }
        }
    }
    repli
}

#[derive(Debug, PartialEq, Eq)]
pub enum Echec {
    Limite,
    Indisponible,
}

pub struct Sirene {
    url: String,
    http: reqwest::Client,
    intervalle: Duration,
    dernier: Mutex<Option<Instant>>,
}

impl Sirene {
    pub fn new(url: &str, delai: Duration, intervalle: Duration) -> Self {
        Self {
            url: url.to_string(),
            http: commun::http::client(delai),
            intervalle,
            dernier: Mutex::new(None),
        }
    }

    async fn attendre(&self) {
        let mut dernier = self.dernier.lock().await;
        if let Some(d) = *dernier {
            let ecoule = d.elapsed();
            if ecoule < self.intervalle {
                tokio::time::sleep(self.intervalle - ecoule).await;
            }
        }
        *dernier = Some(Instant::now());
    }

    async fn interroger(&self, texte: &str) -> Result<Option<Value>, Echec> {
        self.attendre().await;
        let reponse = self
            .http
            .get(&self.url)
            .query(&[("q", texte), ("page", "1"), ("per_page", "10")])
            .send()
            .await
            .map_err(|_| Echec::Indisponible)?;
        match reponse.status().as_u16() {
            200 => {}
            404 => return Ok(None),
            429 => return Err(Echec::Limite),
            _ => return Err(Echec::Indisponible),
        }
        reponse
            .json()
            .await
            .map(Some)
            .map_err(|_| Echec::Indisponible)
    }

    pub async fn chercher(&self, r: &Requete) -> Result<Option<Etablissement>, Echec> {
        let mut repli = None;
        for texte in r.textes() {
            let Some(corps) = self.interroger(&texte).await? else {
                continue;
            };
            match choisir(&corps, r) {
                Some(e) if e.naf != SIEGE_DE_GROUPE => return Ok(Some(e)),
                Some(e) => repli = repli.or(Some(e)),
                None => {}
            }
        }
        Ok(repli)
    }
}

#[derive(Clone, Debug)]
pub struct Candidat {
    pub id: i64,
    pub sub: String,
    pub requete: Requete,
}

pub async fn candidats(
    c: &mut PgConnection,
    sub: Option<&str>,
) -> Result<Vec<Candidat>, sqlx::Error> {
    let lignes: Vec<(i64, String, String, bool)> = sqlx::query_as(
        "SELECT m.id, m.sub, m.cle, COALESCE(bool_or(o.type = 'carte' AND o.commercant_brut IS NOT NULL), false)
         FROM commercants m JOIN operations o ON o.commercant_id = m.id AND o.sub = m.sub
         WHERE ($1::text IS NULL OR m.sub = $1)
           AND m.naf IS NULL AND m.categorie IS NULL AND NOT m.ambigu
           AND o.categorie IS NULL AND o.type IN ('carte', 'prelevement')
         GROUP BY m.id, m.sub, m.cle
         ORDER BY m.id",
    )
    .bind(sub)
    .fetch_all(&mut *c)
    .await?;
    Ok(lignes
        .into_iter()
        .filter_map(|(id, sub, cle, carte)| {
            requete(&cle, carte).map(|requete| Candidat { id, sub, requete })
        })
        .collect())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bilan {
    pub requetes: usize,
    pub trouves: usize,
    pub non_trouves: usize,
    pub echecs: usize,
    pub limite: bool,
    pub personnes: usize,
}

async fn memoriser(
    pool: &PgPool,
    r: &Requete,
    e: Option<&Etablissement>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO sirene_cache (requete, trouve, siret, nom, naf, commune, cherche_le)
         VALUES ($1, $2, $3, $4, $5, $6, now())
         ON CONFLICT (requete) DO UPDATE
         SET trouve = EXCLUDED.trouve, siret = EXCLUDED.siret, nom = EXCLUDED.nom, naf = EXCLUDED.naf,
             commune = EXCLUDED.commune, cherche_le = EXCLUDED.cherche_le",
    )
    .bind(r.cle())
    .bind(e.is_some())
    .bind(e.and_then(|e| e.siret.as_deref()))
    .bind(e.and_then(|e| e.nom.as_deref()))
    .bind(e.map(|e| e.naf.as_str()))
    .bind(e.and_then(|e| e.commune.as_deref()))
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn resoudre(
    pool: &PgPool,
    coffre: &Coffre,
    sirene: &Sirene,
) -> Result<Bilan, sqlx::Error> {
    let tous = {
        let mut c = pool.acquire().await?;
        candidats(&mut c, None).await?
    };
    let mut par_requete: BTreeMap<String, (Requete, BTreeSet<String>)> = BTreeMap::new();
    for x in tous {
        par_requete
            .entry(x.requete.cle())
            .or_insert_with(|| (x.requete.clone(), BTreeSet::new()))
            .1
            .insert(x.sub);
    }
    let cles: Vec<String> = par_requete.keys().cloned().collect();
    let connues: Vec<(String, bool)> = sqlx::query_as(
        "SELECT requete, trouve FROM sirene_cache
         WHERE requete = ANY($1)
           AND (trouve OR cherche_le > now() - make_interval(days => $2))",
    )
    .bind(&cles)
    .bind(NON_TROUVE_RETENTE)
    .fetch_all(pool)
    .await?;
    let mut bilan = Bilan::default();
    let mut a_reclasser: BTreeSet<String> = BTreeSet::new();
    for (cle, (r, subs)) in &par_requete {
        match connues.iter().find(|(c, _)| c == cle) {
            Some((_, true)) => {
                a_reclasser.extend(subs.iter().cloned());
                continue;
            }
            Some((_, false)) => continue,
            None => {}
        }
        if bilan.requetes >= REQUETES_PAR_PASSE {
            break;
        }
        bilan.requetes += 1;
        match sirene.chercher(r).await {
            Ok(Some(e)) => {
                memoriser(pool, r, Some(&e)).await?;
                bilan.trouves += 1;
                a_reclasser.extend(subs.iter().cloned());
            }
            Ok(None) => {
                memoriser(pool, r, None).await?;
                bilan.non_trouves += 1;
            }
            Err(Echec::Limite) => {
                bilan.limite = true;
                break;
            }
            Err(Echec::Indisponible) => bilan.echecs += 1,
        }
    }
    for sub in &a_reclasser {
        let mut tx = pool.begin().await?;
        personnes::verrouiller(&mut tx, sub).await?;
        classement::classer_personne(&mut tx, coffre, sub).await?;
        tx.commit().await?;
    }
    bilan.personnes = a_reclasser.len();
    Ok(bilan)
}

pub async fn tourner(
    pool: PgPool,
    coffre: std::sync::Arc<Coffre>,
    sirene: std::sync::Arc<Sirene>,
    reveil: std::sync::Arc<tokio::sync::Notify>,
) {
    loop {
        tokio::select! {
            () = reveil.notified() => {},
            () = tokio::time::sleep(PERIODE) => {},
        }
        match resoudre(&pool, &coffre, &sirene).await {
            Ok(b) if b.requetes > 0 || b.personnes > 0 => tracing::info!(
                "SIRENE : {} requête(s), {} trouvé(s), {} non trouvé(s), {} échec(s){}, {} personne(s) reclassée(s)",
                b.requetes,
                b.trouves,
                b.non_trouves,
                b.echecs,
                if b.limite { ", limite atteinte" } else { "" },
                b.personnes
            ),
            Ok(_) => {}
            Err(e) => tracing::warn!("SIRENE : base : {e}"),
        }
    }
}
