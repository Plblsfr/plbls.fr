use std::{
    collections::{BTreeMap, HashSet},
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
};

use axum::http::StatusCode;

use super::{
    chiffrement::Coffre,
    depot,
    modele::{Etat, Injection},
};
use crate::{
    etat::AppState,
    http::Erreur,
    moteur::{Montage, TypeMontage},
    services::{Ajouts, Service, actions, fichiers},
};

pub const CIBLE: &str = "/run/secrets";

pub fn indisponible() -> Erreur {
    Erreur::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "vault_unavailable",
        "coffre non chargé",
    )
}

fn creer_dossier(d: &Path) -> std::io::Result<()> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(d)
}

pub fn securiser_racine(racine: &Path) -> std::io::Result<()> {
    if racine.is_dir() {
        std::fs::set_permissions(racine, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

fn ecrire_fichier(dossier: &Path, cle: &str, contenu: &[u8]) -> std::io::Result<PathBuf> {
    let final_ = dossier.join(cle);
    let temp = dossier.join(format!(".{cle}.tmp"));
    let _ = std::fs::remove_file(&temp);
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o444)
        .open(&temp)?;
    f.write_all(contenu)?;
    f.sync_all()?;
    std::fs::rename(&temp, &final_)?;
    Ok(final_)
}

pub fn empreinte(coffre: &Coffre, etat: &Etat, service: &str) -> Option<String> {
    let valeurs = etat.empreinte_service(service);
    (!valeurs.is_empty()).then(|| coffre.empreinte(service, &valeurs))
}

pub async fn empreintes(state: &AppState) -> Result<BTreeMap<String, String>, Erreur> {
    let Some(coffre) = state.coffre() else {
        return Ok(BTreeMap::new());
    };
    let etat = depot::charger(state.base(), Some(coffre)).await?;
    Ok(etat
        .services
        .iter()
        .chain(etat.entrees.keys().map(|(p, _)| p))
        .filter_map(|s| empreinte(coffre, &etat, s).map(|e| (s.clone(), e)))
        .collect())
}

pub fn preparer(etat: &Etat, racine: &Path, service: &str) -> std::io::Result<Ajouts> {
    let mut ajouts = Ajouts::default();
    let dossier = racine.join(service);
    let mut fichiers = vec![];
    for (cle, (e, _)) in etat.effectif(service) {
        ajouts
            .valeurs
            .push((cle.to_string(), e.valeur.texte().to_string()));
        match e.injection {
            Injection::Env => ajouts
                .env
                .push((cle.to_string(), e.valeur.texte().to_string())),
            Injection::Fichier => fichiers.push((cle, e)),
        }
    }
    if fichiers.is_empty() && !dossier.exists() {
        return Ok(ajouts);
    }
    creer_dossier(&dossier)?;
    for (cle, e) in &fichiers {
        let source = ecrire_fichier(&dossier, cle, e.valeur.texte().as_bytes())?;
        ajouts.montages.push(Montage {
            genre: TypeMontage::Hote,
            source: source.to_string_lossy().into_owned(),
            cible: format!("{CIBLE}/{cle}"),
            lecture_seule: true,
        });
    }
    for f in std::fs::read_dir(&dossier)? {
        let f = f?;
        let nom = f.file_name();
        if !fichiers.iter().any(|(c, _)| std::ffi::OsStr::new(c) == nom) {
            std::fs::remove_file(f.path())?;
        }
    }
    Ok(ajouts)
}

fn echec_fichiers(service: &str, e: std::io::Error) -> Erreur {
    tracing::error!("coffre : fichiers de secrets de {service} non écrits : {e}");
    Erreur::interne()
}

pub async fn ajouts(state: &AppState, s: &Service) -> Result<Ajouts, Erreur> {
    let coffre = state.coffre().ok_or_else(indisponible)?;
    let etat = depot::charger(state.base(), Some(coffre)).await?;
    let mut a = preparer(&etat, &state.config().dossier_secrets, &s.nom)
        .map_err(|e| echec_fichiers(&s.nom, e))?;
    a.empreinte = empreinte(coffre, &etat, &s.nom);
    let gardes = actions::conteneurs_du_service(state.moteur(), &s.nom)
        .await
        .ok()
        .map(|cs| {
            cs.into_iter()
                .flat_map(|c| c.montages.into_iter().map(|m| m.source))
                .collect::<HashSet<_>>()
        });
    let montages = fichiers::preparer(
        &state.config().dossier_fichiers,
        &s.nom,
        &s.definition,
        gardes.as_ref(),
    )
    .map_err(|e| {
        tracing::error!("fichiers de configuration de {} non écrits : {e}", s.nom);
        Erreur::interne()
    })?;
    a.montages.extend(montages);
    let dumps =
        crate::services::dump::montages(&state.config().dossier_dumps, &s.nom).map_err(|e| {
            tracing::error!("dump d'initialisation de {} non monté : {e}", s.nom);
            Erreur::interne()
        })?;
    a.montages.extend(dumps);
    Ok(a)
}

pub async fn masquer(state: &AppState, s: &Service, commande: &mut [String]) {
    let Some(brute) = &s.definition.commande else {
        return;
    };
    let noms: HashSet<&str> = brute
        .iter()
        .filter_map(|a| crate::services::variables_interpolees(a).ok())
        .flatten()
        .collect();
    if noms.is_empty() {
        return;
    }
    let etat = match state.coffre() {
        Some(c) => depot::charger(state.base(), Some(c)).await.ok(),
        None => None,
    };
    let Some(etat) = etat else {
        for a in commande.iter_mut() {
            *a = "***".into();
        }
        return;
    };
    let mut valeurs: Vec<(&str, &str)> = etat
        .effectif(&s.nom)
        .into_iter()
        .filter(|(k, (e, _))| noms.contains(k) && !e.valeur.texte().is_empty())
        .map(|(k, (e, _))| (k, e.valeur.texte()))
        .collect();
    valeurs.sort_by_key(|(_, v)| std::cmp::Reverse(v.len()));
    for a in commande.iter_mut() {
        for (k, v) in &valeurs {
            if a.contains(v) {
                *a = a.replace(v, &format!("${{{k}}}"));
            }
        }
    }
}

pub async fn restaurer(state: &AppState) -> Result<usize, Erreur> {
    let coffre = state.coffre().ok_or_else(indisponible)?;
    let etat = depot::charger(state.base(), Some(coffre)).await?;
    let racine = &state.config().dossier_secrets;
    securiser_racine(racine).map_err(|e| echec_fichiers("*", e))?;
    let mut n = 0;
    for s in &etat.services {
        let a = preparer(&etat, &state.config().dossier_secrets, s)
            .map_err(|e| echec_fichiers(s, e))?;
        n += a.montages.len();
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::MetadataExt;

    use super::*;
    use crate::coffre::modele::{COMMUN, entree_test};

    #[test]
    fn variables_et_fichiers_d_un_service() {
        let d = tempfile::tempdir().unwrap();
        let mut e = Etat::default();
        e.services.insert("web".into());
        let mut fichier = entree_test("-----BEGIN-----", true);
        fichier.injection = Injection::Fichier;
        e.entrees.insert(("web".into(), "TLS_KEY".into()), fichier);
        e.entrees.insert(
            ("web".into(), "RUST_LOG".into()),
            entree_test("info", false),
        );
        e.entrees.insert(
            (COMMUN.into(), "REDIS_PASSWORD".into()),
            entree_test("r3dis", true),
        );
        e.entrees
            .insert((COMMUN.into(), "AUTRE".into()), entree_test("non", false));
        e.heritages.insert(("web".into(), "REDIS_PASSWORD".into()));
        std::fs::create_dir_all(d.path().join("web")).unwrap();
        std::fs::write(d.path().join("web/ANCIEN"), "x").unwrap();
        let a = preparer(&e, d.path(), "web").unwrap();
        assert_eq!(
            a.env,
            vec![
                ("REDIS_PASSWORD".to_string(), "r3dis".to_string()),
                ("RUST_LOG".to_string(), "info".to_string())
            ]
        );
        assert_eq!(
            a.valeurs
                .iter()
                .map(|(k, _)| k.as_str())
                .collect::<Vec<_>>(),
            ["REDIS_PASSWORD", "RUST_LOG", "TLS_KEY"]
        );
        assert_eq!(a.valeurs[2].1, "-----BEGIN-----");
        assert_eq!(a.montages.len(), 1);
        assert_eq!(a.montages[0].cible, "/run/secrets/TLS_KEY");
        assert!(a.montages[0].lecture_seule);
        let chemin = d.path().join("web/TLS_KEY");
        assert_eq!(a.montages[0].source, chemin.to_string_lossy());
        assert_eq!(std::fs::read_to_string(&chemin).unwrap(), "-----BEGIN-----");
        assert_eq!(std::fs::metadata(&chemin).unwrap().mode() & 0o777, 0o444);
        assert!(!d.path().join("web/ANCIEN").exists());
        preparer(&e, d.path(), "web").unwrap();
        e.entrees
            .remove(&("web".to_string(), "TLS_KEY".to_string()));
        assert!(preparer(&e, d.path(), "web").unwrap().montages.is_empty());
        assert!(!chemin.exists());
        assert!(preparer(&e, d.path(), "api").unwrap().env.is_empty());
        assert!(!d.path().join("api").exists());
    }

    #[test]
    fn racine_des_secrets_en_0700() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let racine = d.path().join("secrets");
        securiser_racine(&racine).unwrap();
        assert!(!racine.exists());
        std::fs::create_dir(&racine).unwrap();
        std::fs::set_permissions(&racine, std::fs::Permissions::from_mode(0o755)).unwrap();
        securiser_racine(&racine).unwrap();
        assert_eq!(std::fs::metadata(&racine).unwrap().mode() & 0o777, 0o700);
        let mut e = Etat::default();
        let mut fichier = entree_test("x", true);
        fichier.injection = Injection::Fichier;
        e.entrees.insert(("web".into(), "K".into()), fichier);
        let autre = d.path().join("neuf");
        preparer(&e, &autre, "web").unwrap();
        assert_eq!(std::fs::metadata(&autre).unwrap().mode() & 0o777, 0o700);
    }
}
