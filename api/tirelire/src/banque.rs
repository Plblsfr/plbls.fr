use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Days, NaiveDate, Utc};
use rand::RngExt;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

use crate::{
    chiffrement::{self, Coffre},
    classement,
    cmb::{self, Genre, Sens},
    droits::Droit,
    enablebanking::{Aspsp, EnableBanking, Panne, Session, Transaction},
    etat::AppState,
    garde::{Personne, interdit},
    http::{bd, corps, erreur, identifiant, introuvable, ok, sans_contenu},
    identite::justificatif,
    import, personnes,
};

pub const NOM_BANQUE: &str = "enablebanking";
pub const AUTORISATION: Duration = Duration::from_secs(30 * 60);
pub const CACHE_BANQUES: Duration = Duration::from_secs(3600);
pub const CONSENTEMENT_MAX: i64 = 180 * 24 * 3600;
pub const CONSENTEMENT_DEFAUT: i64 = 90 * 24 * 3600;
pub const INTERVALLE_FOND: Duration = Duration::from_secs(6 * 3600);
pub const VERIFICATION_FOND: Duration = Duration::from_secs(600);
pub const ATTENTE_MANUELLE: i64 = 15 * 60;
pub const RECOUVREMENT: u64 = 10;
pub const LIBELLE_MAX: usize = 300;
pub const PAYS: &str = "FR";

pub struct Banque {
    pub client: EnableBanking,
    pub retour: String,
    pub app: String,
    cache: Mutex<HashMap<String, (Instant, Vec<Aspsp>)>>,
}

impl Banque {
    pub fn new(client: EnableBanking, retour: &str, app: &str) -> Self {
        Self {
            client,
            retour: retour.to_string(),
            app: app.to_string(),
            cache: Mutex::default(),
        }
    }

    pub async fn banques(&self, pays: &str) -> Result<Vec<Aspsp>, Panne> {
        if let Some((quand, liste)) = self.cache.lock().unwrap().get(pays)
            && quand.elapsed() < CACHE_BANQUES
        {
            return Ok(liste.clone());
        }
        let mut liste = self.client.banques(pays).await?;
        liste.sort_by_key(|a| a.name.to_lowercase());
        self.cache
            .lock()
            .unwrap()
            .insert(pays.to_string(), (Instant::now(), liste.clone()));
        Ok(liste)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ligne {
    pub reference: String,
    pub date_operation: NaiveDate,
    pub date_valeur: NaiveDate,
    pub date_achat: Option<NaiveDate>,
    pub genre: Genre,
    pub section: String,
    pub libelle: String,
    pub details: Vec<String>,
    pub commercant: Option<String>,
    pub montant: i64,
    pub sens: Sens,
}

pub fn centimes(texte: &str) -> Option<i64> {
    let t = texte.trim().trim_start_matches(['-', '+']);
    let (entiers, decimales) = t.split_once('.').unwrap_or((t, ""));
    if entiers.is_empty()
        || !entiers.chars().all(|c| c.is_ascii_digit())
        || !decimales.chars().all(|c| c.is_ascii_digit())
        || decimales.len() > 2 && decimales[2..].chars().any(|c| c != '0')
    {
        return None;
    }
    let mut d: String = decimales.chars().take(2).collect();
    while d.len() < 2 {
        d.push('0');
    }
    entiers
        .parse::<i64>()
        .ok()?
        .checked_mul(100)?
        .checked_add(d.parse::<i64>().ok()?)
}

fn propre(texte: &str) -> String {
    let t: String = texte
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .take(LIBELLE_MAX)
        .collect();
    t
}

pub fn empreinte(t: &Ligne) -> String {
    let texte = format!(
        "{}|{}|{}|{}|{}",
        t.date_operation,
        t.montant,
        t.sens.cle(),
        t.libelle,
        t.details.join("\n")
    );
    Sha256::digest(texte.as_bytes())
        .iter()
        .take(16)
        .map(|o| format!("{o:02x}"))
        .collect()
}

pub fn convertir(t: &Transaction) -> Option<Ligne> {
    if t.status != "BOOK" {
        return None;
    }
    let devise = t.transaction_amount.currency.as_str();
    if !devise.is_empty() && devise != "EUR" {
        return None;
    }
    let sens = match t.credit_debit_indicator.as_str() {
        "CRDT" => Sens::Credit,
        "DBIT" => Sens::Debit,
        _ => return None,
    };
    let montant = centimes(&t.transaction_amount.amount)?;
    let date_operation = t.booking_date.or(t.value_date).or(t.transaction_date)?;
    let date_valeur = t.value_date.unwrap_or(date_operation);
    let contrepartie = match sens {
        Sens::Debit => t.creditor.as_ref(),
        Sens::Credit => t.debtor.as_ref(),
    }
    .and_then(|p| p.name.as_deref())
    .map(propre)
    .filter(|n| !n.is_empty());
    let section = t
        .bank_transaction_code
        .as_ref()
        .and_then(|c| c.description.as_deref())
        .map(propre)
        .unwrap_or_default();
    let mut lignes: Vec<String> = t
        .remittance_information
        .iter()
        .map(|l| propre(l))
        .filter(|l| !l.is_empty())
        .collect();
    lignes.dedup();
    let libelle = if lignes.is_empty() {
        contrepartie
            .clone()
            .or_else(|| (!section.is_empty()).then(|| section.clone()))
            .unwrap_or_else(|| "OPERATION".into())
    } else {
        lignes.remove(0)
    };
    let mut details = lignes;
    if let Some(c) = &contrepartie
        && !libelle.contains(c.as_str())
        && !details.contains(c)
    {
        details.push(c.clone());
    }
    let majuscules = cmb::sans_accent(&libelle).to_uppercase();
    let mots: Vec<&str> = majuscules.split_whitespace().collect();
    let (mut genre, mut date_achat, mut commercant) = cmb::genre_des_mots(&mots, date_operation);
    if genre == Genre::Autre
        && t.merchant_category_code
            .as_deref()
            .is_some_and(|c| !c.is_empty())
    {
        genre = Genre::Carte;
        date_achat = t.transaction_date.filter(|d| *d != date_operation);
        commercant = Some(contrepartie.clone().unwrap_or_else(|| libelle.clone()));
    }
    if genre == Genre::Carte && date_achat.is_none() {
        date_achat = t.transaction_date.filter(|d| *d != date_operation);
    }
    let mut ligne = Ligne {
        reference: String::new(),
        date_operation,
        date_valeur,
        date_achat,
        genre,
        section,
        libelle,
        details,
        commercant,
        montant,
        sens,
    };
    ligne.reference = match t.entry_reference.as_deref().map(str::trim) {
        Some(r) if !r.is_empty() => format!("ref:{}", propre(r)),
        _ => format!("h:{}", empreinte(&ligne)),
    };
    Some(ligne)
}

pub fn couverte_par_un_releve(releves: &[(NaiveDate, NaiveDate)], jour: NaiveDate) -> bool {
    releves
        .iter()
        .any(|(debut, arrete)| *debut < jour && jour <= *arrete)
}

pub fn lignes(transactions: &[Transaction]) -> Vec<Ligne> {
    let mut vues: HashMap<String, usize> = HashMap::new();
    let mut sortie = Vec::new();
    for t in transactions {
        let Some(mut l) = convertir(t) else { continue };
        let n = vues.entry(l.reference.clone()).or_default();
        *n += 1;
        if *n > 1 {
            l.reference = format!("{}#{n}", l.reference);
        }
        sortie.push(l);
    }
    sortie
}

fn etat_aleatoire() -> String {
    let octets: [u8; 32] = rand::rng().random();
    octets.iter().map(|o| format!("{o:02x}")).collect()
}

fn indisponible() -> Response {
    erreur(
        StatusCode::SERVICE_UNAVAILABLE,
        "bank_unavailable",
        "connexion bancaire non configurée",
    )
}

fn panne(p: &Panne) -> Response {
    tracing::warn!("Enable Banking : {}", p.code());
    match p {
        Panne::Limite => erreur(
            StatusCode::TOO_MANY_REQUESTS,
            "bank_rate_limited",
            "la banque limite le nombre de synchronisations, réessayer dans quelques heures",
        ),
        _ => erreur(
            StatusCode::BAD_GATEWAY,
            "bank_error",
            "Enable Banking ou la banque n'a pas répondu correctement",
        ),
    }
}

fn banque_de(state: &AppState) -> Result<&Banque, Response> {
    state.banque().ok_or_else(indisponible)
}

pub async fn lister_banques(State(state): State<AppState>) -> Result<Response, Response> {
    let b = banque_de(&state)?;
    let liste = b.banques(PAYS).await.map_err(|p| panne(&p))?;
    let banques: Vec<Value> = liste
        .iter()
        .map(|a| json!({ "name": a.name, "country": a.country, "logo": a.logo, "bic": a.bic, "beta": a.beta }))
        .collect();
    Ok(ok(&json!({ "banks": banques })))
}

const LIAISON: &str = "SELECT jsonb_build_object(
        'id', l.id, 'bank', l.banque, 'country', l.pays, 'valid_until', l.valide_jusqu_au,
        'state', CASE WHEN l.etat = 'active' AND l.valide_jusqu_au < now() THEN 'expiree' ELSE l.etat END,
        'synced_at', l.synchro_le, 'error', l.erreur, 'created_at', l.cree_le,
        'accounts', COALESCE((SELECT jsonb_agg(jsonb_build_object(
            'id', c.id, 'chiffre', encode(c.iban_chiffre, 'base64'), 'name', c.nom, 'synced_from', c.synchro_debut, 'synced_through', c.synchro_fin,
            'operations', (SELECT count(*) FROM operations o WHERE o.compte_id = c.id AND o.reference IS NOT NULL))
            ORDER BY c.id) FROM comptes c WHERE c.liaison_id = l.id), '[]'::jsonb))
    FROM liaisons l
    WHERE l.sub = $1 AND ($2::bigint IS NULL OR l.id = $2)
    ORDER BY l.id";

fn ouvrir_liaison(coffre: &Coffre, liaison: &mut Value) -> Result<(), sqlx::Error> {
    for c in liaison
        .get_mut("accounts")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        chiffrement::ouvrir_json(coffre, c)?;
    }
    Ok(())
}

async fn liaison_json(
    pool: &PgPool,
    coffre: &Coffre,
    sub: &str,
    id: i64,
) -> Result<Option<Value>, sqlx::Error> {
    let mut liaison: Option<Value> = sqlx::query_scalar(LIAISON)
        .bind(sub)
        .bind(Some(id))
        .fetch_optional(pool)
        .await?;
    if let Some(l) = liaison.as_mut() {
        ouvrir_liaison(coffre, l)?;
    }
    Ok(liaison)
}

pub async fn lister_liaisons(
    State(state): State<AppState>,
    p: Personne,
) -> Result<Response, Response> {
    let mut liaisons: Vec<Value> = sqlx::query_scalar(LIAISON)
        .bind(p.sub())
        .bind(None::<i64>)
        .fetch_all(state.pool())
        .await
        .map_err(bd)?;
    for l in liaisons.iter_mut() {
        ouvrir_liaison(state.coffre(), l).map_err(bd)?;
    }
    let enabled = state.banque().is_some() && (p.droits.bank || !liaisons.is_empty());
    Ok(ok(&json!({ "enabled": enabled, "links": liaisons })))
}

#[derive(Deserialize)]
struct Demande {
    bank: String,
    #[serde(default)]
    country: Option<String>,
}

async fn deja_liee(pool: &PgPool, sub: &str) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM liaisons WHERE sub = $1)")
        .bind(sub)
        .fetch_one(pool)
        .await
}

pub async fn lier(
    State(state): State<AppState>,
    p: Personne,
    octets: axum::body::Bytes,
) -> Result<Response, Response> {
    let b = banque_de(&state)?;
    if !p.droits.bank && !deja_liee(state.pool(), p.sub()).await.map_err(bd)? {
        return Err(interdit(Droit::Banque));
    }
    let d: Demande = corps(
        &octets,
        "corps attendu : {\"bank\": \"<nom de la banque>\"}",
    )?;
    let pays = d.country.unwrap_or_else(|| PAYS.into());
    let liste = b.banques(&pays).await.map_err(|p| panne(&p))?;
    let Some(aspsp) = liste.iter().find(|a| a.name == d.bank) else {
        return Err(erreur(
            StatusCode::BAD_REQUEST,
            "unknown_bank",
            "banque inconnue d'Enable Banking",
        ));
    };
    let duree = aspsp
        .maximum_consent_validity
        .filter(|s| *s > 0)
        .unwrap_or(CONSENTEMENT_DEFAUT)
        .min(CONSENTEMENT_MAX);
    let valide = Utc::now() + chrono::Duration::seconds(duree - 60);
    let etat = etat_aleatoire();
    let pool = state.pool();
    let mut tx = pool.begin().await.map_err(bd)?;
    personnes::verrouiller(&mut tx, p.sub()).await.map_err(bd)?;
    sqlx::query("DELETE FROM autorisations WHERE expire_le < now()")
        .execute(&mut *tx)
        .await
        .map_err(bd)?;
    sqlx::query(
        "INSERT INTO autorisations (etat, sub, banque, pays, expire_le)
         VALUES ($1, $2, $3, $4, now() + make_interval(secs => $5))",
    )
    .bind(&etat)
    .bind(p.sub())
    .bind(&aspsp.name)
    .bind(&aspsp.country)
    .bind(AUTORISATION.as_secs_f64())
    .execute(&mut *tx)
    .await
    .map_err(bd)?;
    tx.commit().await.map_err(bd)?;
    let url = b
        .client
        .autoriser(&aspsp.name, &aspsp.country, valide, &etat, &b.retour)
        .await
        .map_err(|p| panne(&p))?;
    Ok(ok(&json!({ "url": url })))
}

#[derive(Deserialize, Default)]
pub struct Retour {
    #[serde(default)]
    code: Option<String>,
    #[serde(default)]
    state: Option<String>,
    #[serde(default)]
    error: Option<String>,
}

fn vers_app(app: &str, issue: &str) -> Response {
    let sep = if app.contains('?') { '&' } else { '?' };
    let cible = format!("{app}{sep}banque={issue}");
    let mut r = StatusCode::SEE_OTHER.into_response();
    if let Ok(v) = HeaderValue::from_str(&cible) {
        r.headers_mut().insert(header::LOCATION, v);
    }
    r.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

pub async fn enregistrer_session(
    pool: &PgPool,
    coffre: &Coffre,
    sub: &str,
    s: &Session,
) -> Result<(i64, usize, Vec<String>), sqlx::Error> {
    let mut tx = pool.begin().await?;
    personnes::verrouiller(&mut tx, sub).await?;
    let liaison: i64 = sqlx::query_scalar(
        "INSERT INTO liaisons (sub, session, banque, pays, valide_jusqu_au)
         VALUES ($1, $2, $3, $4, $5) RETURNING id",
    )
    .bind(sub)
    .bind(&s.session_id)
    .bind(&s.aspsp.name)
    .bind(&s.aspsp.country)
    .bind(s.access.valid_until)
    .fetch_one(&mut *tx)
    .await?;
    let mut lies = 0;
    for c in &s.accounts {
        let Some(iban) = c
            .account_id
            .iban
            .as_deref()
            .map(|i| i.split_whitespace().collect::<String>().to_uppercase())
            .filter(|i| !i.is_empty())
        else {
            continue;
        };
        if c.currency
            .as_deref()
            .is_some_and(|d| !d.is_empty() && d != "EUR")
        {
            continue;
        }
        let nom = c
            .name
            .as_deref()
            .or(c.product.as_deref())
            .or(c.details.as_deref())
            .map(propre)
            .unwrap_or_default();
        let bic = c
            .account_servicer
            .as_ref()
            .and_then(|s| s.bic_fi.clone())
            .unwrap_or_default();
        sqlx::query(
            "INSERT INTO comptes (sub, banque, iban_chiffre, iban_empreinte, bic, nom, liaison_id, uid)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
             ON CONFLICT (sub, iban_empreinte) DO UPDATE
             SET liaison_id = EXCLUDED.liaison_id, uid = EXCLUDED.uid, nom = EXCLUDED.nom,
                 bic = CASE WHEN comptes.bic = '' THEN EXCLUDED.bic ELSE comptes.bic END",
        )
        .bind(sub)
        .bind(NOM_BANQUE)
        .bind(coffre.chiffrer(&iban))
        .bind(coffre.empreinte(&iban))
        .bind(&bic)
        .bind(&nom)
        .bind(liaison)
        .bind(&c.uid)
        .execute(&mut *tx)
        .await?;
        lies += 1;
    }
    let anciennes: Vec<String> = sqlx::query_scalar(
        "DELETE FROM liaisons l WHERE l.sub = $1 AND l.id <> $2
         AND NOT EXISTS (SELECT 1 FROM comptes c WHERE c.liaison_id = l.id)
         RETURNING l.session",
    )
    .bind(sub)
    .bind(liaison)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok((liaison, lies, anciennes))
}

pub async fn retour(
    State(state): State<AppState>,
    entetes: HeaderMap,
    Query(q): Query<Retour>,
) -> Response {
    let Some(b) = state.banque() else {
        return indisponible();
    };
    let app = b.app.clone();
    let Some(etat) = q.state.filter(|s| !s.is_empty()) else {
        return vers_app(&app, "refus");
    };
    let pool = state.pool();
    let coffre = state.coffre();
    let autorisation: Option<String> = match sqlx::query_scalar(
        "DELETE FROM autorisations WHERE etat = $1 AND expire_le > now() RETURNING sub",
    )
    .bind(&etat)
    .fetch_optional(pool)
    .await
    {
        Ok(a) => a,
        Err(e) => return bd(e),
    };
    let Some(sub) = autorisation else {
        return vers_app(&app, "expiree");
    };
    if let Ok(id) = state
        .identites()
        .resoudre(justificatif(&entetes).as_ref())
        .await
        && id.sub != sub
    {
        tracing::warn!("retour de banque refusé : autre session dans le navigateur");
        return vers_app(&app, "refus");
    }
    if q.error.is_some() {
        return vers_app(&app, "annulee");
    }
    let Some(code) = q.code.filter(|c| !c.is_empty()) else {
        return vers_app(&app, "refus");
    };
    let session = match b.client.ouvrir(&code).await {
        Ok(s) => s,
        Err(p) => {
            tracing::warn!("session Enable Banking refusée : {}", p.code());
            return vers_app(&app, "erreur");
        }
    };
    let (liaison, lies, mut a_fermer) =
        match enregistrer_session(pool, coffre, &sub, &session).await {
            Ok(r) => r,
            Err(e) => return bd(e),
        };
    tracing::info!("banque liée : {lies} compte(s)");
    if lies == 0 {
        if let Err(e) = sqlx::query("DELETE FROM liaisons WHERE id = $1")
            .bind(liaison)
            .execute(pool)
            .await
        {
            return bd(e);
        }
        a_fermer.push(session.session_id.clone());
    }
    for s in &a_fermer {
        if let Err(p) = b.client.fermer(s).await {
            tracing::warn!("session Enable Banking non fermée : {}", p.code());
        }
    }
    if lies == 0 {
        return vers_app(&app, "sans_compte");
    }
    let s = state.clone();
    tokio::spawn(async move {
        if let Err(e) = synchroniser(&s, liaison).await {
            tracing::warn!("première synchronisation : {e}");
        }
    });
    vers_app(&app, "liee")
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Bilan {
    pub ajoutees: usize,
    pub comptes: usize,
}

async fn marquer(pool: &PgPool, liaison: i64, p: &Panne) -> Result<(), sqlx::Error> {
    let etat = match p {
        Panne::Session(c) if c == "REVOKED_SESSION" || c == "CLOSED_SESSION" => Some("revoquee"),
        Panne::Session(_) => Some("expiree"),
        _ => None,
    };
    sqlx::query("UPDATE liaisons SET erreur = $2, etat = COALESCE($3, etat) WHERE id = $1")
        .bind(liaison)
        .bind(p.code())
        .bind(etat)
        .execute(pool)
        .await?;
    Ok(())
}

async fn inserer(
    pool: &PgPool,
    coffre: &Coffre,
    sub: &str,
    compte: i64,
    lignes: &[Ligne],
    premiere: bool,
    aujourd_hui: NaiveDate,
) -> Result<usize, sqlx::Error> {
    let mut tx = pool.begin().await?;
    personnes::verrouiller(&mut tx, sub).await?;
    let releves: Vec<(NaiveDate, NaiveDate)> =
        sqlx::query_as("SELECT debut, date_arrete FROM releves WHERE compte_id = $1")
            .bind(compte)
            .fetch_all(&mut *tx)
            .await?;
    let mut ajoutees = 0;
    for l in lignes {
        if couverte_par_un_releve(&releves, l.date_operation) {
            continue;
        }
        let commercant = import::commercant(
            &mut tx,
            sub,
            l.genre.cle(),
            &l.libelle,
            l.commercant.as_deref(),
        )
        .await?;
        let r = sqlx::query(
            "INSERT INTO operations (sub, compte_id, reference, date_operation, date_valeur, date_achat,
                                     type, section, libelle, details, commercant_brut, montant, sens, commercant_id)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
             ON CONFLICT (compte_id, reference) WHERE reference IS NOT NULL DO NOTHING",
        )
        .bind(sub)
        .bind(compte)
        .bind(&l.reference)
        .bind(l.date_operation)
        .bind(l.date_valeur)
        .bind(l.date_achat)
        .bind(l.genre.cle())
        .bind(&l.section)
        .bind(&l.libelle)
        .bind(&l.details)
        .bind(&l.commercant)
        .bind(l.montant)
        .bind(l.sens.cle())
        .bind(commercant)
        .execute(&mut *tx)
        .await?;
        ajoutees += usize::try_from(r.rows_affected()).unwrap_or(0);
    }
    let debut = if premiere {
        lignes
            .iter()
            .map(|l| l.date_operation)
            .min()
            .unwrap_or(aujourd_hui)
            .pred_opt()
    } else {
        None
    };
    sqlx::query(
        "UPDATE comptes SET synchro_debut = COALESCE(synchro_debut, $2), synchro_fin = $3 WHERE id = $1",
    )
    .bind(compte)
    .bind(debut.unwrap_or(aujourd_hui))
    .bind(aujourd_hui)
    .execute(&mut *tx)
    .await?;
    classement::classer_personne(&mut tx, coffre, sub).await?;
    tx.commit().await?;
    Ok(ajoutees)
}

pub async fn synchroniser(state: &AppState, liaison: i64) -> Result<Bilan, SynchroErreur> {
    let b = state.banque().ok_or(SynchroErreur::Indisponible)?;
    let pool = state.pool();
    let ligne: Option<(String, String, DateTime<Utc>)> =
        sqlx::query_as("SELECT sub, etat, valide_jusqu_au FROM liaisons WHERE id = $1")
            .bind(liaison)
            .fetch_optional(pool)
            .await?;
    let Some((sub, etat, valide)) = ligne else {
        return Err(SynchroErreur::Introuvable);
    };
    if etat != "active" || valide < Utc::now() {
        return Err(SynchroErreur::Inactive);
    }
    let comptes: Vec<(i64, String, Option<NaiveDate>)> = sqlx::query_as(
        "SELECT id, uid, synchro_fin FROM comptes WHERE liaison_id = $1 AND uid IS NOT NULL ORDER BY id",
    )
    .bind(liaison)
    .fetch_all(pool)
    .await?;
    let aujourd_hui = Utc::now().date_naive();
    let mut bilan = Bilan::default();
    for (compte, uid, fin) in comptes {
        let depuis = fin.and_then(|f| f.checked_sub_days(Days::new(RECOUVREMENT)));
        let transactions = match b.client.transactions(&uid, depuis).await {
            Ok(t) => t,
            Err(p) => {
                marquer(pool, liaison, &p).await?;
                return Err(SynchroErreur::Panne(p));
            }
        };
        let lignes = lignes(&transactions);
        bilan.ajoutees += inserer(
            pool,
            state.coffre(),
            &sub,
            compte,
            &lignes,
            fin.is_none(),
            aujourd_hui,
        )
        .await?;
        bilan.comptes += 1;
    }
    sqlx::query("UPDATE liaisons SET synchro_le = now(), erreur = NULL WHERE id = $1")
        .bind(liaison)
        .execute(pool)
        .await?;
    tracing::info!(
        "synchronisation : {} compte(s), {} opération(s) ajoutée(s)",
        bilan.comptes,
        bilan.ajoutees
    );
    state.relancer_sirene();
    Ok(bilan)
}

#[derive(Debug)]
pub enum SynchroErreur {
    Indisponible,
    Introuvable,
    Inactive,
    Panne(Panne),
    Base(sqlx::Error),
}

impl From<sqlx::Error> for SynchroErreur {
    fn from(e: sqlx::Error) -> Self {
        SynchroErreur::Base(e)
    }
}

impl std::fmt::Display for SynchroErreur {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SynchroErreur::Indisponible => write!(f, "connexion bancaire non configurée"),
            SynchroErreur::Introuvable => write!(f, "liaison introuvable"),
            SynchroErreur::Inactive => write!(f, "liaison expirée ou révoquée"),
            SynchroErreur::Panne(p) => write!(f, "Enable Banking : {}", p.code()),
            SynchroErreur::Base(e) => write!(f, "base : {e}"),
        }
    }
}

pub async fn synchroniser_maintenant(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
) -> Result<Response, Response> {
    let id = identifiant(&id)?;
    banque_de(&state)?;
    let recente: Option<bool> = sqlx::query_scalar(
        "SELECT synchro_le IS NOT NULL AND synchro_le > now() - make_interval(secs => $3)
         FROM liaisons WHERE id = $1 AND sub = $2",
    )
    .bind(id)
    .bind(p.sub())
    .bind(ATTENTE_MANUELLE as f64)
    .fetch_optional(state.pool())
    .await
    .map_err(bd)?;
    match recente {
        None => return Err(introuvable()),
        Some(true) => {
            return Err(erreur(
                StatusCode::TOO_MANY_REQUESTS,
                "too_soon",
                "déjà synchronisé il y a moins de 15 minutes",
            ));
        }
        Some(false) => {}
    }
    let bilan = match synchroniser(&state, id).await {
        Ok(b) => b,
        Err(SynchroErreur::Inactive) => {
            return Err(erreur(
                StatusCode::CONFLICT,
                "link_inactive",
                "accès expiré ou révoqué : reconnecter la banque",
            ));
        }
        Err(SynchroErreur::Panne(p)) => return Err(panne(&p)),
        Err(SynchroErreur::Base(e)) => return Err(bd(e)),
        Err(SynchroErreur::Introuvable) => return Err(introuvable()),
        Err(SynchroErreur::Indisponible) => return Err(indisponible()),
    };
    let liaison = liaison_json(state.pool(), state.coffre(), p.sub(), id)
        .await
        .map_err(bd)?
        .ok_or_else(introuvable)?;
    let questions = import::a_confirmer(state.pool(), p.sub())
        .await
        .map_err(bd)?;
    Ok(ok(&json!({
        "link": liaison,
        "added": bilan.ajoutees,
        "questions": questions,
    })))
}

pub async fn delier(
    State(state): State<AppState>,
    p: Personne,
    Path(id): Path<String>,
) -> Result<Response, Response> {
    let id = identifiant(&id)?;
    let mut tx = state.pool().begin().await.map_err(bd)?;
    personnes::verrouiller(&mut tx, p.sub()).await.map_err(bd)?;
    sqlx::query("UPDATE comptes SET uid = NULL WHERE liaison_id = $1 AND sub = $2")
        .bind(id)
        .bind(p.sub())
        .execute(&mut *tx)
        .await
        .map_err(bd)?;
    let session: Option<String> =
        sqlx::query_scalar("DELETE FROM liaisons WHERE id = $1 AND sub = $2 RETURNING session")
            .bind(id)
            .bind(p.sub())
            .fetch_optional(&mut *tx)
            .await
            .map_err(bd)?;
    let Some(session) = session else {
        return Err(introuvable());
    };
    tx.commit().await.map_err(bd)?;
    if let Some(b) = state.banque()
        && let Err(e) = b.client.fermer(&session).await
    {
        tracing::warn!("session Enable Banking non fermée : {}", e.code());
    }
    Ok(sans_contenu())
}

pub async fn a_synchroniser(pool: &PgPool) -> Result<Vec<i64>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT id FROM liaisons WHERE etat = 'active' AND valide_jusqu_au > now()
         AND (synchro_le IS NULL OR synchro_le < now() - make_interval(secs => $1))
         ORDER BY synchro_le NULLS FIRST, id",
    )
    .bind(INTERVALLE_FOND.as_secs_f64())
    .fetch_all(pool)
    .await
}

pub async fn tourner(state: AppState) {
    let mut t = tokio::time::interval(VERIFICATION_FOND);
    loop {
        t.tick().await;
        let liste = match a_synchroniser(state.pool()).await {
            Ok(l) => l,
            Err(e) => {
                tracing::warn!("synchronisation de fond : base : {e}");
                continue;
            }
        };
        for id in liste {
            if let Err(e) = synchroniser(&state, id).await {
                tracing::warn!("synchronisation de fond : {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enablebanking::{CodeOperation, Montant, Partie};

    fn t(montant: &str, sens: &str, info: &[&str]) -> Transaction {
        Transaction {
            transaction_amount: Montant {
                amount: montant.into(),
                currency: "EUR".into(),
            },
            credit_debit_indicator: sens.into(),
            status: "BOOK".into(),
            booking_date: NaiveDate::from_ymd_opt(2025, 3, 4),
            value_date: NaiveDate::from_ymd_opt(2025, 3, 4),
            remittance_information: info.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        }
    }

    fn jour(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    #[test]
    fn montants_en_centimes() {
        for (texte, attendu) in [
            ("12.30", Some(1230)),
            ("12.3", Some(1230)),
            ("12", Some(1200)),
            ("-4.05", Some(405)),
            ("0.5", Some(50)),
            ("1234567.89", Some(123_456_789)),
            ("12.300", Some(1230)),
            ("12.301", None),
            ("", None),
            ("abc", None),
            ("1,20", None),
        ] {
            assert_eq!(centimes(texte), attendu, "{texte}");
        }
    }

    #[test]
    fn carte_lue_comme_sur_le_releve() {
        let l = convertir(&t(
            "23.40",
            "DBIT",
            &["CARTE 02/03 BOULANGERIE DUPAIN RENNES"],
        ))
        .unwrap();
        assert_eq!(l.genre, Genre::Carte);
        assert_eq!(l.date_achat, Some(jour("2025-03-02")));
        assert_eq!(l.commercant.as_deref(), Some("BOULANGERIE DUPAIN RENNES"));
        assert_eq!((l.montant, l.sens), (2340, Sens::Debit));
        assert!(l.reference.starts_with("h:"));
    }

    #[test]
    fn types_et_contrepartie() {
        let mut v = t("1500.00", "CRDT", &["VIR SEPA SALAIRE MARS"]);
        v.debtor = Some(Partie {
            name: Some("ENTREPRISE EXEMPLE".into()),
        });
        v.entry_reference = Some("E123".into());
        let l = convertir(&v).unwrap();
        assert_eq!(l.genre, Genre::Virement);
        assert_eq!(l.sens, Sens::Credit);
        assert_eq!(l.details, vec!["ENTREPRISE EXEMPLE".to_string()]);
        assert_eq!(l.reference, "ref:E123");

        let mut sans = t("9.99", "DBIT", &[]);
        sans.creditor = Some(Partie {
            name: Some("Musique  en ligne".into()),
        });
        sans.merchant_category_code = Some("5815".into());
        sans.transaction_date = Some(jour("2025-03-01"));
        let l = convertir(&sans).unwrap();
        assert_eq!(l.libelle, "Musique en ligne");
        assert_eq!(l.genre, Genre::Carte);
        assert_eq!(l.commercant.as_deref(), Some("Musique en ligne"));
        assert_eq!(l.date_achat, Some(jour("2025-03-01")));

        let mut code = t("2.00", "DBIT", &[]);
        code.bank_transaction_code = Some(CodeOperation {
            description: Some("Frais bancaires".into()),
            ..Default::default()
        });
        let l = convertir(&code).unwrap();
        assert_eq!(
            (l.libelle.as_str(), l.section.as_str()),
            ("Frais bancaires", "Frais bancaires")
        );
        assert_eq!(l.genre, Genre::Autre);
    }

    #[test]
    fn ecartees() {
        let mut attente = t("1.00", "DBIT", &["X"]);
        attente.status = "PDNG".into();
        assert!(convertir(&attente).is_none());
        let mut devise = t("1.00", "DBIT", &["X"]);
        devise.transaction_amount.currency = "USD".into();
        assert!(convertir(&devise).is_none());
        assert!(convertir(&t("1.00", "AUTRE", &["X"])).is_none());
        let mut sans_date = t("1.00", "DBIT", &["X"]);
        sans_date.booking_date = None;
        sans_date.value_date = None;
        assert!(convertir(&sans_date).is_none());
    }

    #[test]
    fn seules_les_periodes_des_releves_sont_ecartees() {
        let releves = [
            (jour("2026-01-31"), jour("2026-02-28")),
            (jour("2026-03-31"), jour("2026-04-30")),
        ];
        for (j, couverte) in [
            ("2025-06-15", false),
            ("2026-01-31", false),
            ("2026-02-01", true),
            ("2026-02-28", true),
            ("2026-03-15", false),
            ("2026-04-30", true),
            ("2026-05-01", false),
        ] {
            assert_eq!(couverte_par_un_releve(&releves, jour(j)), couverte, "{j}");
        }
        assert!(!couverte_par_un_releve(&[], jour("2026-02-01")));
    }

    #[test]
    fn references_uniques_dans_une_lecture() {
        let a = t("3.00", "DBIT", &["CARTE 03/03 CAFE"]);
        let l = lignes(&[
            a.clone(),
            a.clone(),
            t("3.00", "DBIT", &["CARTE 03/03 AUTRE"]),
        ]);
        assert_eq!(l.len(), 3);
        assert_eq!(l[1].reference, format!("{}#2", l[0].reference));
        assert_ne!(l[2].reference, l[0].reference);
        assert_eq!(lignes(&[a.clone(), a])[1].reference, l[1].reference);
    }

    #[test]
    fn retour_vers_l_app() {
        let r = vers_app("https://estompe.plbls.fr/#/tirelire/import", "liee");
        assert_eq!(r.status(), StatusCode::SEE_OTHER);
        assert_eq!(
            r.headers()[header::LOCATION],
            "https://estompe.plbls.fr/#/tirelire/import?banque=liee"
        );
        let r = vers_app("https://a.fr/#/t?x=1", "refus");
        assert_eq!(
            r.headers()[header::LOCATION],
            "https://a.fr/#/t?x=1&banque=refus"
        );
    }
}
