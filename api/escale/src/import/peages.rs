use std::collections::HashSet;

use sqlx::PgPool;

use super::{
    LOT,
    csv::{Tableau, champ, lire as lire_csv, nombre},
};
use crate::{
    geo::{Point, en_france},
    peage::cle_nom,
};

#[derive(Debug, PartialEq)]
pub struct Gare {
    pub nom: String,
    pub cle: String,
    pub point: Point,
}

#[derive(Debug, PartialEq)]
pub struct Tarif {
    pub reseau: String,
    pub entree: String,
    pub sortie: String,
    pub classe: i16,
    pub prix_cents: i32,
}

pub fn lire_gares(octets: &[u8]) -> Result<Vec<Gare>, String> {
    let t = lire_csv(octets)?;
    let (c_nom, c_lat, c_lon) = (
        t.colonne(&["nom", "name"]),
        t.colonne(&["lat", "@lat", "latitude"]),
        t.colonne(&["lon", "@lon", "longitude"]),
    );
    if c_nom.is_none() || c_lat.is_none() || c_lon.is_none() {
        return Err("CSV des gares : colonnes nom, lat et lon attendues".into());
    }
    let sortie: Vec<Gare> = t
        .lignes
        .iter()
        .filter_map(|l| {
            let nom = champ(l, c_nom).to_string();
            let point = Point::new(nombre(champ(l, c_lat))?, nombre(champ(l, c_lon))?);
            let cle = cle_nom(&nom);
            (!cle.is_empty() && en_france(point)).then_some(Gare { nom, cle, point })
        })
        .collect();
    if sortie.is_empty() {
        return Err("aucune gare valide".into());
    }
    Ok(sortie)
}

fn colonne_classe(t: &Tableau, k: u8) -> Option<usize> {
    let noms = [
        format!("classe {k}"),
        format!("classe{k}"),
        format!("cl{k}"),
        format!("c{k}"),
        format!("tarif classe {k}"),
        format!("prix classe {k}"),
    ];
    let refs: Vec<&str> = noms.iter().map(String::as_str).collect();
    t.colonne(&refs).or_else(|| {
        if k == 1 {
            t.colonne_prefixe("prix")
                .or_else(|| t.colonne_prefixe("tarif"))
        } else {
            None
        }
    })
}

pub fn lire_tarifs(octets: &[u8]) -> Result<Vec<Tarif>, String> {
    let t = lire_csv(octets)?;
    let (c_entree, c_sortie) = (t.colonne_prefixe("entree"), t.colonne_prefixe("sortie"));
    let classes: Vec<(i16, usize)> = (1..=5u8)
        .filter_map(|k| colonne_classe(&t, k).map(|c| (i16::from(k), c)))
        .collect();
    if c_entree.is_none() || c_sortie.is_none() || classes.is_empty() {
        return Err("CSV des tarifs : colonnes entrée, sortie et classe 1 attendues".into());
    }
    let c_reseau = t.colonne(&["reseau", "societe"]);
    let mut vus = HashSet::new();
    let mut sortie = Vec::new();
    for l in &t.lignes {
        let (entree, sortie_nom) = (champ(l, c_entree), champ(l, c_sortie));
        let (ce, cs) = (cle_nom(entree), cle_nom(sortie_nom));
        if ce.is_empty() || cs.is_empty() || ce == cs {
            continue;
        }
        let reseau = match champ(l, c_reseau) {
            "" => "APRR".to_string(),
            r => r.to_string(),
        };
        for (classe, c) in &classes {
            let Some(euros) = nombre(champ(l, Some(*c))).filter(|e| (0.0..100_000.0).contains(e))
            else {
                continue;
            };
            if !vus.insert((reseau.clone(), ce.clone(), cs.clone(), *classe)) {
                continue;
            }
            sortie.push(Tarif {
                reseau: reseau.clone(),
                entree: entree.to_string(),
                sortie: sortie_nom.to_string(),
                classe: *classe,
                prix_cents: (euros * 100.0).round() as i32,
            });
        }
    }
    if sortie.is_empty() {
        return Err("aucun tarif valide".into());
    }
    Ok(sortie)
}

pub async fn enregistrer_gares(pool: &PgPool, gares: Vec<Gare>) -> Result<usize, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM voyage_peage_gares")
        .execute(&mut *tx)
        .await?;
    for lot in gares.chunks(LOT) {
        sqlx::query(
            "INSERT INTO voyage_peage_gares (nom, nom_cle, lat, lon)
             SELECT * FROM UNNEST($1::text[], $2::text[], $3::float8[], $4::float8[])",
        )
        .bind(lot.iter().map(|g| g.nom.clone()).collect::<Vec<_>>())
        .bind(lot.iter().map(|g| g.cle.clone()).collect::<Vec<_>>())
        .bind(lot.iter().map(|g| g.point.lat).collect::<Vec<_>>())
        .bind(lot.iter().map(|g| g.point.lon).collect::<Vec<_>>())
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(gares.len())
}

pub async fn enregistrer_tarifs(pool: &PgPool, tarifs: Vec<Tarif>) -> Result<usize, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM voyage_peage_tarifs")
        .execute(&mut *tx)
        .await?;
    for lot in tarifs.chunks(LOT) {
        sqlx::query(
            "INSERT INTO voyage_peage_tarifs (reseau, entree_cle, sortie_cle, entree, sortie, classe, prix_cents)
             SELECT * FROM UNNEST($1::text[], $2::text[], $3::text[], $4::text[], $5::text[], $6::smallint[], $7::int[])
             ON CONFLICT DO NOTHING",
        )
        .bind(lot.iter().map(|t| t.reseau.clone()).collect::<Vec<_>>())
        .bind(lot.iter().map(|t| cle_nom(&t.entree)).collect::<Vec<_>>())
        .bind(lot.iter().map(|t| cle_nom(&t.sortie)).collect::<Vec<_>>())
        .bind(lot.iter().map(|t| t.entree.clone()).collect::<Vec<_>>())
        .bind(lot.iter().map(|t| t.sortie.clone()).collect::<Vec<_>>())
        .bind(lot.iter().map(|t| t.classe).collect::<Vec<_>>())
        .bind(lot.iter().map(|t| t.prix_cents).collect::<Vec<_>>())
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(tarifs.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gares_overpass_et_tarifs() {
        let g = lire_gares(
            b"@lat\t@lon\tname\n47.0\t4.85\tPeage de Beaune\n47.1\t4.9\t\n40.0\t-3.0\tMadrid\n",
        )
        .unwrap();
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].cle, "beaune");
        let t = lire_tarifs(
            "Entrée;Sortie;Classe 1;Classe 2\nBeaune;Nuits-Saint-Georges;2,90;4,40\nBeaune;Beaune;1;1\nDijon;Pouilly;x;7\n".as_bytes(),
        )
        .unwrap();
        assert_eq!(t.len(), 3);
        assert_eq!(
            (t[0].reseau.as_str(), t[0].classe, t[0].prix_cents),
            ("APRR", 1, 290)
        );
        assert_eq!((t[1].classe, t[1].prix_cents), (2, 440));
        assert_eq!(
            (t[2].entree.as_str(), t[2].classe, t[2].prix_cents),
            ("Dijon", 2, 700)
        );
        let t = lire_tarifs(b"reseau,gare entree,gare sortie,prix\nAREA,Lyon,Vienne,3.10\n");
        assert!(t.is_err());
        let t =
            lire_tarifs(b"reseau,entree gare,sortie gare,prix\nAREA,Lyon,Vienne,3.10\n").unwrap();
        assert_eq!((t[0].reseau.as_str(), t[0].prix_cents), ("AREA", 310));
        assert!(lire_gares(b"x,y\n1,2\n").is_err());
    }
}
