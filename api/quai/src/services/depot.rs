use sqlx::{Row, SqliteConnection, SqlitePool, sqlite::SqliteRow};

use super::{Definition, EtatVoulu, Service, Strategie};
use crate::{http::Erreur, moteur::Redemarrage};

macro_rules! choisir {
    ($fin:literal) => {
        concat!("SELECT nom, image, tag, commande, variables, volumes, reseaux, ports, healthcheck, strategie, redemarrage, delai_arret_s, delai_drainage_s, complements, etat_voulu, cree_le, modifie_le FROM services ", $fin)
    };
}

fn json<T: serde::de::DeserializeOwned>(l: &SqliteRow, col: &str) -> Result<T, Erreur> {
    let texte: Option<String> = l.get(col);
    serde_json::from_str(texte.as_deref().unwrap_or("null")).map_err(|e| {
        tracing::error!("colonne {col} illisible : {e}");
        Erreur::interne()
    })
}

fn ligne(l: &SqliteRow) -> Result<Service, Erreur> {
    let illisible = |col: &str| {
        tracing::error!("colonne {col} illisible");
        Erreur::interne()
    };
    let delai: i64 = l.get("delai_arret_s");
    let drainage: i64 = l.get("delai_drainage_s");
    let mut definition = Definition {
        image: l.get("image"),
        tag: l.get("tag"),
        commande: json(l, "commande")?,
        variables: json(l, "variables")?,
        volumes: json(l, "volumes")?,
        reseaux: json(l, "reseaux")?,
        ports: json(l, "ports")?,
        healthcheck: json(l, "healthcheck")?,
        strategie: Strategie::lire(l.get("strategie")).ok_or_else(|| illisible("strategie"))?,
        redemarrage: Redemarrage::lire(l.get("redemarrage"))
            .ok_or_else(|| illisible("redemarrage"))?,
        delai_arret_s: u32::try_from(delai).map_err(|_| illisible("delai_arret_s"))?,
        delai_drainage_s: u32::try_from(drainage).map_err(|_| illisible("delai_drainage_s"))?,
        cap_drop: vec![],
        cap_add: vec![],
        sans_nouveaux_privileges: false,
        racine_lecture_seule: false,
        tmpfs: vec![],
        utilisateur: None,
        fichiers: vec![],
        dependances: vec![],
        origine: None,
    };
    definition.regler_complements(json(l, "complements")?);
    Ok(Service {
        nom: l.get("nom"),
        definition,
        etat_voulu: EtatVoulu::lire(l.get("etat_voulu")),
        cree_le: l.get("cree_le"),
        modifie_le: l.get("modifie_le"),
    })
}

fn texte<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string(v).unwrap_or_default()
}

pub async fn lister(base: &SqlitePool) -> Result<Vec<Service>, Erreur> {
    sqlx::query(choisir!("ORDER BY nom"))
        .fetch_all(base)
        .await?
        .iter()
        .map(ligne)
        .collect()
}

pub async fn lire(base: &SqlitePool, nom: &str) -> Result<Option<Service>, Erreur> {
    sqlx::query(choisir!("WHERE nom = ?"))
        .bind(nom)
        .fetch_optional(base)
        .await?
        .as_ref()
        .map(ligne)
        .transpose()
}

pub async fn exiger(base: &SqlitePool, nom: &str) -> Result<Service, Erreur> {
    lire(base, nom)
        .await?
        .ok_or_else(|| Erreur::introuvable(format!("service {nom} inconnu")))
}

pub async fn creer_sur(c: &mut SqliteConnection, nom: &str, d: &Definition) -> Result<(), Erreur> {
    let maintenant = chrono::Utc::now().to_rfc3339();
    let r = sqlx::query(
        "INSERT INTO services (nom, image, tag, commande, variables, volumes, reseaux, ports, healthcheck,
         strategie, redemarrage, delai_arret_s, delai_drainage_s, complements, cree_le, modifie_le)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT (nom) DO NOTHING",
    )
    .bind(nom)
    .bind(&d.image)
    .bind(&d.tag)
    .bind(d.commande.as_ref().map(texte))
    .bind(texte(&d.variables))
    .bind(texte(&d.volumes))
    .bind(texte(&d.reseaux))
    .bind(texte(&d.ports))
    .bind(d.healthcheck.as_ref().map(texte))
    .bind(d.strategie.texte())
    .bind(d.redemarrage.docker())
    .bind(i64::from(d.delai_arret_s))
    .bind(i64::from(d.delai_drainage_s))
    .bind(texte(&d.complements()))
    .bind(&maintenant)
    .bind(&maintenant)
    .execute(&mut *c)
    .await?;
    if r.rows_affected() == 0 {
        return Err(Erreur::conflit(
            "service_exists",
            format!("le service {nom} existe déjà"),
        ));
    }
    Ok(())
}

pub async fn creer(base: &SqlitePool, nom: &str, d: &Definition) -> Result<Service, Erreur> {
    creer_sur(&mut *base.acquire().await?, nom, d).await?;
    exiger(base, nom).await
}

pub async fn remplacer_sur(
    c: &mut SqliteConnection,
    nom: &str,
    d: &Definition,
) -> Result<(), Erreur> {
    let r = sqlx::query(
        "UPDATE services SET image = ?, tag = ?, commande = ?, variables = ?, volumes = ?, reseaux = ?,
         ports = ?, healthcheck = ?, strategie = ?, redemarrage = ?, delai_arret_s = ?,
         delai_drainage_s = ?, complements = ?, modifie_le = ?
         WHERE nom = ?",
    )
    .bind(&d.image)
    .bind(&d.tag)
    .bind(d.commande.as_ref().map(texte))
    .bind(texte(&d.variables))
    .bind(texte(&d.volumes))
    .bind(texte(&d.reseaux))
    .bind(texte(&d.ports))
    .bind(d.healthcheck.as_ref().map(texte))
    .bind(d.strategie.texte())
    .bind(d.redemarrage.docker())
    .bind(i64::from(d.delai_arret_s))
    .bind(i64::from(d.delai_drainage_s))
    .bind(texte(&d.complements()))
    .bind(chrono::Utc::now().to_rfc3339())
    .bind(nom)
    .execute(&mut *c)
    .await?;
    if r.rows_affected() == 0 {
        return Err(Erreur::introuvable(format!("service {nom} inconnu")));
    }
    Ok(())
}

pub async fn remplacer(base: &SqlitePool, nom: &str, d: &Definition) -> Result<Service, Erreur> {
    remplacer_sur(&mut *base.acquire().await?, nom, d).await?;
    exiger(base, nom).await
}

pub async fn supprimer(base: &SqlitePool, nom: &str) -> Result<(), Erreur> {
    let r = sqlx::query("DELETE FROM services WHERE nom = ?")
        .bind(nom)
        .execute(base)
        .await?;
    if r.rows_affected() == 0 {
        return Err(Erreur::introuvable(format!("service {nom} inconnu")));
    }
    Ok(())
}

pub async fn regler_etat_voulu(
    base: &SqlitePool,
    nom: &str,
    etat: EtatVoulu,
) -> Result<(), Erreur> {
    sqlx::query("UPDATE services SET etat_voulu = ? WHERE nom = ?")
        .bind(etat.texte())
        .bind(nom)
        .execute(base)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn aller_retour_en_base() {
        let b = crate::base::memoire().await;
        let d = super::super::exemple();
        let s = creer(&b, "web", &d).await.unwrap();
        assert_eq!(s.definition, d);
        assert_eq!(s.etat_voulu, EtatVoulu::Arrete);
        assert_eq!(
            creer(&b, "web", &d).await.unwrap_err().code,
            "service_exists"
        );
        let mut d2 = d.clone();
        d2.tag = "2".into();
        d2.commande = Some(vec!["serve".into()]);
        d2.healthcheck = None;
        d2.strategie = Strategie::BleuVert;
        d2.delai_drainage_s = 90;
        assert_eq!(remplacer(&b, "web", &d2).await.unwrap().definition, d2);
        let complet = super::super::exemple_complet();
        assert_eq!(
            remplacer(&b, "web", &complet).await.unwrap().definition,
            complet
        );
        assert_eq!(
            creer(&b, "livekit", &complet).await.unwrap().definition,
            complet
        );
        assert_eq!(remplacer(&b, "web", &d2).await.unwrap().definition, d2);
        let brut: String = sqlx::query_scalar("SELECT complements FROM services WHERE nom = 'web'")
            .fetch_one(&b)
            .await
            .unwrap();
        assert_eq!(brut, "{}");
        regler_etat_voulu(&b, "web", EtatVoulu::Demarre)
            .await
            .unwrap();
        assert_eq!(
            lire(&b, "web").await.unwrap().unwrap().etat_voulu,
            EtatVoulu::Demarre
        );
        supprimer(&b, "web").await.unwrap();
        supprimer(&b, "livekit").await.unwrap();
        assert_eq!(supprimer(&b, "web").await.unwrap_err().code, "not_found");
        assert!(lire(&b, "web").await.unwrap().is_none());
        assert_eq!(
            remplacer(&b, "web", &d).await.unwrap_err().code,
            "not_found"
        );
    }
}
