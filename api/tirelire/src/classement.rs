use sqlx::PgConnection;

use crate::{chiffrement::Coffre, naf, normalisation, sirene};

const PRET: [&str; 3] = ["ECH PRET", "ECHEANCE PRET", "REMBOURSEMENT PRET"];
const IMPOTS: [&str; 9] = [
    "DGFIP",
    "IMPOT",
    "IMPOTS",
    "TRESOR PUBLIC",
    "FINANCES PUBLIQUES",
    "TAXE FONCIERE",
    "TAXE HABITATION",
    "TAXE D HABITATION",
    "AMENDE",
];
const FRAIS: [&str; 7] = [
    "COTISATION",
    "FRAIS",
    "COMMISSION",
    "COMMISSIONS",
    "AGIOS",
    "INTERETS DEBITEURS",
    "COM INTERVENTION",
];
const LIVRETS: [&str; 9] = [
    "LIVRET", "LDD", "LDDS", "LEP", "PEL", "CEL", "EPARGNE", "LIV A", "LIVRET A",
];
const REVENUS: [&str; 14] = [
    "SALAIRE",
    "SALAIRES",
    "PAIE",
    "CAF",
    "ALLOCATIONS FAMILIALES",
    "POLE EMPLOI",
    "FRANCE TRAVAIL",
    "RETRAITE",
    "PENSION",
    "CARSAT",
    "AGIRC",
    "ARRCO",
    "PRIME ACTIVITE",
    "INDEMNITES JOURNALIERES",
];

pub struct Operation<'a> {
    pub genre: &'a str,
    pub section: &'a str,
    pub libelle: &'a str,
    pub details: &'a [String],
    pub sens: &'a str,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Commercant<'a> {
    pub categorie: Option<&'a str>,
    pub ambigu: bool,
    pub naf: Option<&'a str>,
}

#[derive(Clone, Debug, Default)]
pub struct Epargne {
    pub reperes: Vec<String>,
}

impl Epargne {
    pub fn new(comptes: &[(String, String)]) -> Self {
        let reperes = comptes
            .iter()
            .flat_map(|(iban, numero)| [compact(iban), compact(numero)])
            .filter(|r| r.len() >= 8)
            .collect();
        Self { reperes }
    }

    fn vise(&self, texte_compact: &str) -> bool {
        self.reperes.iter().any(|r| texte_compact.contains(r))
    }
}

fn compact(texte: &str) -> String {
    texte
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

fn un_de(texte: &str, mots: &[&str]) -> bool {
    mots.iter().any(|m| normalisation::contient(texte, m))
}

pub fn regle_de_type(op: &Operation<'_>, epargne: &Epargne) -> Option<&'static str> {
    let complet = std::iter::once(op.libelle)
        .chain(op.details.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join(" ");
    let texte = normalisation::texte(&complet);
    let libelle = normalisation::texte(op.libelle);
    let virement = matches!(op.genre, "virement" | "virement_instantane");
    if op.genre == "echeance_pret" || (op.genre != "carte" && un_de(&libelle, &PRET)) {
        return Some("logement");
    }
    if virement && (un_de(&texte, &LIVRETS) || epargne.vise(&compact(&complet))) {
        return Some("epargne");
    }
    if virement && op.sens == "credit" && un_de(&texte, &REVENUS) {
        return Some("revenus");
    }
    if op.genre != "carte" && un_de(&texte, &IMPOTS) {
        return Some("impots_banque");
    }
    let section_frais = normalisation::contient(&normalisation::texte(op.section), "FRAIS");
    if op.genre == "cotisation"
        || (!virement && op.genre != "carte" && (section_frais || un_de(&libelle, &FRAIS)))
    {
        return Some("impots_banque");
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Garder,
    Classer(Option<(&'static str, &'static str)>),
}

fn cle(c: &str) -> Option<&'static str> {
    crate::categories::categorie(c).map(|c| c.cle)
}

pub fn decider(
    op: &Operation<'_>,
    commercant: Option<Commercant<'_>>,
    epargne: &Epargne,
) -> Decision {
    let m = commercant.unwrap_or_default();
    if m.ambigu {
        return Decision::Garder;
    }
    if let Some(c) = m.categorie.and_then(cle) {
        return Decision::Classer(Some((c, "commercant")));
    }
    if let Some(c) = regle_de_type(op, epargne) {
        return Decision::Classer(Some((c, "type")));
    }
    if let Some(c) = m.naf.and_then(naf::categorie) {
        return Decision::Classer(Some((c, "sirene")));
    }
    Decision::Classer(None)
}

#[derive(sqlx::FromRow)]
struct Ligne {
    id: i64,
    genre: String,
    section: String,
    libelle: String,
    details: Vec<String>,
    sens: String,
    categorie: Option<String>,
    origine: Option<String>,
    commercant: bool,
    m_categorie: Option<String>,
    ambigu: bool,
    naf: Option<String>,
}

pub async fn appliquer_cache(c: &mut PgConnection, sub: &str) -> Result<u64, sqlx::Error> {
    let candidats = sirene::candidats(&mut *c, Some(sub)).await?;
    if candidats.is_empty() {
        return Ok(0);
    }
    let requetes: Vec<String> = candidats.iter().map(|x| x.requete.cle()).collect();
    let ids: Vec<i64> = candidats.iter().map(|x| x.id).collect();
    let trouves: Vec<(String, String)> = sqlx::query_as(
        "SELECT requete, naf FROM sirene_cache
         WHERE requete = ANY($1) AND trouve AND naf IS NOT NULL",
    )
    .bind(&requetes)
    .fetch_all(&mut *c)
    .await?;
    let mut maj_ids = Vec::new();
    let mut maj_naf = Vec::new();
    let mut maj_suggestion: Vec<Option<&str>> = Vec::new();
    for (id, requete) in ids.iter().zip(&requetes) {
        if let Some((_, code)) = trouves.iter().find(|(r, _)| r == requete) {
            maj_ids.push(*id);
            maj_naf.push(code.clone());
            maj_suggestion.push(naf::suggestion(code));
        }
    }
    if maj_ids.is_empty() {
        return Ok(0);
    }
    sqlx::query(
        "UPDATE commercants m SET naf = u.naf, suggestion = u.suggestion
         FROM unnest($2::bigint[], $3::text[], $4::text[]) AS u(id, naf, suggestion)
         WHERE m.id = u.id AND m.sub = $1",
    )
    .bind(sub)
    .bind(&maj_ids)
    .bind(&maj_naf)
    .bind(&maj_suggestion)
    .execute(&mut *c)
    .await
    .map(|r| r.rows_affected())
}

pub async fn classer_personne(
    c: &mut PgConnection,
    coffre: &Coffre,
    sub: &str,
) -> Result<(), sqlx::Error> {
    appliquer_cache(c, sub).await?;
    let chiffres: Vec<(Vec<u8>, String)> =
        sqlx::query_as("SELECT iban_chiffre, numero FROM comptes WHERE sub = $1 AND epargne")
            .bind(sub)
            .fetch_all(&mut *c)
            .await?;
    let comptes = chiffres
        .into_iter()
        .map(|(chiffre, numero)| Ok((coffre.ouvrir(&chiffre)?, numero)))
        .collect::<Result<Vec<_>, sqlx::Error>>()?;
    let epargne = Epargne::new(&comptes);
    let lignes: Vec<Ligne> = sqlx::query_as(
        "SELECT o.id, o.type AS genre, o.section, o.libelle, o.details, o.sens, o.categorie, o.origine,
                m.id IS NOT NULL AS commercant, m.categorie AS m_categorie,
                COALESCE(m.ambigu, false) AS ambigu, m.naf
         FROM operations o LEFT JOIN commercants m ON m.id = o.commercant_id AND m.sub = o.sub
         WHERE o.sub = $1 AND o.origine IS DISTINCT FROM 'manuelle'",
    )
    .bind(sub)
    .fetch_all(&mut *c)
    .await?;
    let mut ids = Vec::new();
    let mut categories: Vec<Option<&str>> = Vec::new();
    let mut origines: Vec<Option<&str>> = Vec::new();
    for l in &lignes {
        let op = Operation {
            genre: &l.genre,
            section: &l.section,
            libelle: &l.libelle,
            details: &l.details,
            sens: &l.sens,
        };
        let commercant = l.commercant.then_some(Commercant {
            categorie: l.m_categorie.as_deref(),
            ambigu: l.ambigu,
            naf: l.naf.as_deref(),
        });
        let Decision::Classer(nouveau) = decider(&op, commercant, &epargne) else {
            continue;
        };
        let actuel = l.categorie.as_deref().zip(l.origine.as_deref());
        if actuel != nouveau {
            ids.push(l.id);
            categories.push(nouveau.map(|n| n.0));
            origines.push(nouveau.map(|n| n.1));
        }
    }
    if ids.is_empty() {
        return Ok(());
    }
    sqlx::query(
        "UPDATE operations o SET categorie = u.categorie, origine = u.origine
         FROM unnest($2::bigint[], $3::text[], $4::text[]) AS u(id, categorie, origine)
         WHERE o.id = u.id AND o.sub = $1 AND o.origine IS DISTINCT FROM 'manuelle'",
    )
    .bind(sub)
    .bind(&ids)
    .bind(&categories)
    .bind(&origines)
    .execute(&mut *c)
    .await?;
    Ok(())
}
