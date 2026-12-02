use sqlx::{Row, SqliteConnection, SqlitePool};

use super::{
    chiffrement::Coffre,
    modele::{Entree, Etat, Injection, Valeur},
    operations::Operation,
};
use crate::http::Erreur;

fn illisible(quoi: &str) -> Erreur {
    tracing::error!("coffre : {quoi} illisible");
    Erreur::interne()
}

pub async fn charger(base: &SqlitePool, coffre: Option<&Coffre>) -> Result<Etat, Erreur> {
    let mut c = base.acquire().await?;
    charger_sur(&mut c, coffre).await
}

pub async fn charger_sur(
    c: &mut SqliteConnection,
    coffre: Option<&Coffre>,
) -> Result<Etat, Erreur> {
    let mut etat = Etat {
        dechiffre: coffre.is_some(),
        ..Etat::default()
    };
    etat.services = sqlx::query_scalar("SELECT nom FROM services")
        .fetch_all(&mut *c)
        .await?
        .into_iter()
        .collect();
    let lignes = sqlx::query(
        "SELECT portee, cle, valeur, chiffre, secret, injection, description, cree_le, modifie_le, tourne_le FROM coffre",
    )
    .fetch_all(&mut *c)
    .await?;
    for l in &lignes {
        let portee: String = l.get("portee");
        let cle: String = l.get("cle");
        let secret = l.get::<i64, _>("secret") == 1;
        let valeur = match (secret, coffre) {
            (false, _) => Valeur::from(l.get::<String, _>("valeur")),
            (true, None) => Valeur::default(),
            (true, Some(k)) => {
                let chiffre: Vec<u8> = l.get("chiffre");
                k.dechiffrer_entree(&portee, &cle, &chiffre)
                    .map_err(|_| illisible(&format!("secret {portee}/{cle}")))?
            }
        };
        let entree = Entree {
            valeur,
            secret,
            injection: Injection::lire(l.get("injection")).ok_or_else(|| illisible("injection"))?,
            description: l.get("description"),
            cree_le: l.get("cree_le"),
            modifie_le: l.get("modifie_le"),
            tourne_le: l.get("tourne_le"),
        };
        etat.entrees.insert((portee, cle), entree);
    }
    for l in sqlx::query("SELECT service, cle FROM heritages")
        .fetch_all(&mut *c)
        .await?
    {
        etat.heritages.insert((l.get("service"), l.get("cle")));
    }
    Ok(etat)
}

pub async fn lire_entree(
    base: &SqlitePool,
    coffre: &Coffre,
    portee: &str,
    cle: &str,
) -> Result<Option<Entree>, Erreur> {
    let mut c = base.acquire().await?;
    let mut etat = charger_sur(&mut c, None).await?;
    let Some(mut e) = etat.entrees.remove(&(portee.to_string(), cle.to_string())) else {
        return Ok(None);
    };
    if e.secret {
        let chiffre: Vec<u8> =
            sqlx::query_scalar("SELECT chiffre FROM coffre WHERE portee = ? AND cle = ?")
                .bind(portee)
                .bind(cle)
                .fetch_one(&mut *c)
                .await?;
        e.valeur = coffre
            .dechiffrer_entree(portee, cle, &chiffre)
            .map_err(|_| illisible(&format!("secret {portee}/{cle}")))?;
    }
    Ok(Some(e))
}

pub async fn ecrire(
    c: &mut SqliteConnection,
    coffre: &Coffre,
    avant: &Etat,
    apres: &Etat,
) -> Result<(), Erreur> {
    if !avant.dechiffre || !apres.dechiffre {
        tracing::error!("coffre : écriture d'un état sans les secrets refusée");
        return Err(Erreur::interne());
    }
    for (p, k) in avant.entrees.keys() {
        if !apres.entrees.contains_key(&(p.clone(), k.clone())) {
            sqlx::query("DELETE FROM coffre WHERE portee = ? AND cle = ?")
                .bind(p)
                .bind(k)
                .execute(&mut *c)
                .await?;
        }
    }
    for ((p, k), e) in &apres.entrees {
        if avant.entrees.get(&(p.clone(), k.clone())) == Some(e) {
            continue;
        }
        let (clair, chiffre) = if e.secret {
            (None, Some(coffre.chiffrer_entree(p, k, &e.valeur)))
        } else {
            (Some(e.valeur.texte()), None)
        };
        sqlx::query(
            "INSERT INTO coffre (portee, cle, valeur, chiffre, secret, injection, description, cree_le, modifie_le, tourne_le)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (portee, cle) DO UPDATE SET valeur = excluded.valeur, chiffre = excluded.chiffre,
             secret = excluded.secret, injection = excluded.injection, description = excluded.description,
             cree_le = excluded.cree_le, modifie_le = excluded.modifie_le, tourne_le = excluded.tourne_le",
        )
        .bind(p)
        .bind(k)
        .bind(clair)
        .bind(chiffre)
        .bind(i64::from(e.secret))
        .bind(e.injection.texte())
        .bind(&e.description)
        .bind(&e.cree_le)
        .bind(&e.modifie_le)
        .bind(&e.tourne_le)
        .execute(&mut *c)
        .await?;
    }
    for (s, k) in avant.heritages.difference(&apres.heritages) {
        sqlx::query("DELETE FROM heritages WHERE service = ? AND cle = ?")
            .bind(s)
            .bind(k)
            .execute(&mut *c)
            .await?;
    }
    for (s, k) in apres.heritages.difference(&avant.heritages) {
        sqlx::query("INSERT INTO heritages (service, cle) VALUES (?, ?)")
            .bind(s)
            .bind(k)
            .execute(&mut *c)
            .await?;
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub struct Ligne {
    pub id: i64,
    pub operation: Operation,
    pub cree_le: String,
}

pub async fn brouillon(
    c: &mut SqliteConnection,
    coffre: &Coffre,
    sub: &str,
) -> Result<Vec<Ligne>, Erreur> {
    let lignes = sqlx::query(
        "SELECT id, operation, valeur, cree_le FROM brouillons WHERE sub = ? ORDER BY id",
    )
    .bind(sub)
    .fetch_all(&mut *c)
    .await?;
    lignes
        .iter()
        .map(|l| {
            let texte: String = l.get("operation");
            let op: Operation =
                serde_json::from_str(&texte).map_err(|_| illisible("opération du brouillon"))?;
            let valeur = l
                .get::<Option<Vec<u8>>, _>("valeur")
                .map(|v| {
                    coffre
                        .ouvrir(&[b"brouillon\0", sub.as_bytes()], texte.as_bytes(), &v)
                        .ok()
                        .and_then(Valeur::depuis_octets)
                        .ok_or_else(|| illisible("valeur du brouillon"))
                })
                .transpose()?;
            Ok(Ligne {
                id: l.get("id"),
                operation: op.avec_valeur(valeur),
                cree_le: l.get("cree_le"),
            })
        })
        .collect()
}

pub async fn ajouter_sur(
    c: &mut SqliteConnection,
    coffre: &Coffre,
    sub: &str,
    ops: &[Operation],
) -> Result<(), Erreur> {
    let maintenant = chrono::Utc::now().to_rfc3339();
    for op in ops {
        let texte = serde_json::to_string(op).map_err(|_| Erreur::interne())?;
        let valeur = op.valeur().map(|v| {
            coffre.sceller(
                &[b"brouillon\0", sub.as_bytes()],
                texte.as_bytes(),
                v.texte().as_bytes(),
            )
        });
        sqlx::query("INSERT INTO brouillons (sub, operation, valeur, cree_le) VALUES (?, ?, ?, ?)")
            .bind(sub)
            .bind(&texte)
            .bind(valeur)
            .bind(&maintenant)
            .execute(&mut *c)
            .await?;
    }
    Ok(())
}

pub async fn ajouter(
    base: &SqlitePool,
    coffre: &Coffre,
    sub: &str,
    ops: &[Operation],
) -> Result<(), Erreur> {
    let mut tx = base.begin().await?;
    ajouter_sur(&mut tx, coffre, sub, ops).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn abandonner(c: &mut SqliteConnection, sub: &str) -> Result<u64, Erreur> {
    Ok(sqlx::query("DELETE FROM brouillons WHERE sub = ?")
        .bind(sub)
        .execute(&mut *c)
        .await?
        .rows_affected())
}
