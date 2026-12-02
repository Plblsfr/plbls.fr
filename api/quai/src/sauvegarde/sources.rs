use std::{
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    time::Duration,
};

use super::cibles::{ParametresPostgres, ReferenceCoffre, VolumeCible, base_valide};
use crate::{
    coffre::{depot::lire_entree, modele::Valeur},
    etat::AppState,
    moteur::{Etat, LABEL_EPHEMERE, Labels, Montage, SpecEphemere, TypeMontage},
};

pub const EXECUTIONS: &str = "executions";
pub const RESTAURATIONS: &str = "restaurations";
pub const TRANSIT: &str = "/transit";
pub const POINT_VOLUME: &str = "/volume";
pub const IMAGE_OUTILS: &str = "alpine:3.21";
pub const FICHIER_ETAT: &str = "quai.db";
pub const DELAI_LISTE: Duration = Duration::from_secs(600);
pub const DELAI_COPIE: Duration = Duration::from_secs(6 * 3600);
const LIGNES_ERREUR: usize = 5;

pub type Res<T> = Result<T, String>;

pub fn creer_dossier(d: &Path) -> Res<()> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(d)
        .map_err(|e| format!("dossier {} : {e}", d.display()))
}

pub async fn effacer(chemin: &Path) {
    let r = if chemin.is_dir() {
        tokio::fs::remove_dir_all(chemin).await
    } else {
        tokio::fs::remove_file(chemin).await
    };
    if let Err(e) = r
        && e.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!("{} non effacé : {e}", chemin.display());
    }
}

pub fn dossier_execution(state: &AppState, id: i64) -> PathBuf {
    state
        .config()
        .dossier_sauvegardes
        .join(EXECUTIONS)
        .join(id.to_string())
}

pub fn dossier_restauration(state: &AppState, id: i64) -> PathBuf {
    state
        .config()
        .dossier_sauvegardes
        .join(RESTAURATIONS)
        .join(id.to_string())
}

fn transit(dossier: &Path) -> Montage {
    Montage {
        genre: TypeMontage::Hote,
        source: dossier.to_string_lossy().into_owned(),
        cible: TRANSIT.into(),
        lecture_seule: false,
    }
}

fn volume(nom: &str, lecture_seule: bool) -> Montage {
    Montage {
        genre: TypeMontage::Volume,
        source: nom.into(),
        cible: POINT_VOLUME.into(),
        lecture_seule,
    }
}

fn dans_transit(fichier: &str) -> String {
    format!("{TRANSIT}/{fichier}")
}

pub struct Ephemere<'a> {
    pub image: &'a str,
    pub commande: Vec<String>,
    pub env: Vec<(String, String)>,
    pub montages: Vec<Montage>,
    pub reseau: Option<&'a str>,
    pub delai: Duration,
}

pub async fn executer(state: &AppState, e: Ephemere<'_>) -> Res<Vec<String>> {
    let programme = e.commande.first().cloned().unwrap_or_default();
    let spec = SpecEphemere {
        nom: format!("quai-sauvegarde-{}", super::hex(&super::generer_cle()[..6])),
        image: e.image.into(),
        commande: e.commande,
        env: e.env,
        labels: Labels::from([(LABEL_EPHEMERE.to_string(), "sauvegarde".to_string())]),
        montages: e.montages,
        reseau: e.reseau.map(str::to_string),
        delai: e.delai,
    };
    let s = state
        .moteur()
        .executer(&spec)
        .await
        .map_err(|err| format!("{programme} : {err}"))?;
    if s.code == 0 {
        return Ok(s.journal);
    }
    let fin: Vec<&str> = s
        .journal
        .iter()
        .rev()
        .take(LIGNES_ERREUR)
        .rev()
        .map(String::as_str)
        .collect();
    Err(format!(
        "{programme} a échoué (code {}){}",
        s.code,
        if fin.is_empty() {
            String::new()
        } else {
            format!(" : {}", fin.join(" | "))
        }
    ))
}

pub async fn mot_de_passe(state: &AppState, r: &ReferenceCoffre) -> Res<Valeur> {
    let coffre = state.coffre().ok_or("coffre non chargé")?;
    match lire_entree(state.base(), coffre, &r.portee, &r.cle).await {
        Ok(Some(e)) => Ok(e.valeur),
        Ok(None) => Err(format!(
            "mot de passe : entrée {}/{} absente du coffre",
            r.portee, r.cle
        )),
        Err(e) => Err(format!("mot de passe : {}", e.message)),
    }
}

pub struct Postgres<'a> {
    pub p: &'a ParametresPostgres,
    pub mot_de_passe: Valeur,
}

impl Postgres<'_> {
    fn connexion(&self) -> Vec<String> {
        vec![
            "-h".into(),
            self.p.hote.clone(),
            "-p".into(),
            self.p.port.to_string(),
            "-U".into(),
            self.p.utilisateur.clone(),
        ]
    }

    async fn lancer(
        &self,
        state: &AppState,
        programme: &str,
        args: Vec<String>,
        dossier: &Path,
        delai: Duration,
    ) -> Res<Vec<String>> {
        let mut commande = vec![programme.to_string()];
        commande.extend(self.connexion());
        commande.extend(args);
        executer(
            state,
            Ephemere {
                image: &self.p.image,
                commande,
                env: vec![("PGPASSWORD".into(), self.mot_de_passe.texte().to_string())],
                montages: vec![transit(dossier)],
                reseau: Some(&self.p.reseau),
                delai,
            },
        )
        .await
    }

    pub async fn bases(&self, state: &AppState, dossier: &Path) -> Res<Vec<String>> {
        if !self.p.bases.is_empty() {
            return Ok(self.p.bases.clone());
        }
        let fichier = "bases.txt";
        self.lancer(
            state,
            "psql",
            vec![
                "-d".into(),
                "postgres".into(),
                "-At".into(),
                "-c".into(),
                "select datname from pg_database where not datistemplate and datallowconn order by datname".into(),
                "-o".into(),
                dans_transit(fichier),
            ],
            dossier,
            DELAI_LISTE,
        )
        .await?;
        let chemin = dossier.join(fichier);
        let texte = tokio::fs::read_to_string(&chemin)
            .await
            .map_err(|e| format!("liste des bases illisible : {e}"));
        effacer(&chemin).await;
        let bases: Vec<String> = texte?
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect();
        if bases.is_empty() {
            return Err("aucune base à sauvegarder".into());
        }
        Ok(bases)
    }

    pub async fn dumper(&self, state: &AppState, dossier: &Path, base: &str) -> Res<PathBuf> {
        if !base_valide(base) {
            return Err(format!("nom de base non pris en charge : {base}"));
        }
        let fichier = format!("{base}.dump");
        self.lancer(
            state,
            "pg_dump",
            vec![
                "-Fc".into(),
                "-f".into(),
                dans_transit(&fichier),
                "-d".into(),
                base.into(),
            ],
            dossier,
            DELAI_COPIE,
        )
        .await?;
        present(dossier.join(fichier)).await
    }

    pub async fn creer_base(&self, state: &AppState, dossier: &Path, base: &str) -> Res<()> {
        self.lancer(state, "createdb", vec![base.into()], dossier, DELAI_LISTE)
            .await
            .map(|_| ())
    }

    pub async fn restaurer(
        &self,
        state: &AppState,
        dossier: &Path,
        fichier: &str,
        base: &str,
        nettoyer: bool,
    ) -> Res<()> {
        let mut args = vec!["-d".into(), base.into()];
        if nettoyer {
            args.extend(["--clean".into(), "--if-exists".into()]);
        }
        args.push(dans_transit(fichier));
        self.lancer(state, "pg_restore", args, dossier, DELAI_COPIE)
            .await
            .map(|_| ())
    }
}

async fn present(chemin: PathBuf) -> Res<PathBuf> {
    match tokio::fs::metadata(&chemin).await {
        Ok(m) if m.is_file() => Ok(chemin),
        _ => Err(format!("{} absent après la copie", chemin.display())),
    }
}

pub async fn conteneurs_qui_montent(
    state: &AppState,
    nom: &str,
) -> Res<Vec<crate::moteur::Conteneur>> {
    Ok(state
        .moteur()
        .conteneurs()
        .await
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|c| {
            !c.ephemere()
                && c.montages
                    .iter()
                    .any(|m| m.genre == TypeMontage::Volume && m.source == nom)
        })
        .collect())
}

async fn archiver(state: &AppState, dossier: &Path, nom: &str, fichier: &str) -> Res<()> {
    executer(
        state,
        Ephemere {
            image: IMAGE_OUTILS,
            commande: vec![
                "tar".into(),
                "-cf".into(),
                dans_transit(fichier),
                "-C".into(),
                POINT_VOLUME.into(),
                ".".into(),
            ],
            env: vec![],
            montages: vec![transit(dossier), volume(nom, true)],
            reseau: None,
            delai: DELAI_COPIE,
        },
    )
    .await
    .map(|_| ())
}

pub async fn archiver_volume(state: &AppState, dossier: &Path, v: &VolumeCible) -> Res<PathBuf> {
    let fichier = format!("{}.tar", v.nom);
    if !state
        .moteur()
        .volumes()
        .await
        .map_err(|e| e.to_string())?
        .iter()
        .any(|x| x.nom == v.nom)
    {
        return Err(format!("volume {} introuvable", v.nom));
    }
    let mut en_pause = vec![];
    let mut erreurs = vec![];
    if v.pause {
        match conteneurs_qui_montent(state, &v.nom).await {
            Ok(cs) => {
                for c in cs.iter().filter(|c| c.gere() && c.etat == Etat::EnCours) {
                    match state.moteur().mettre_en_pause(&c.id).await {
                        Ok(()) => en_pause.push(c.clone()),
                        Err(e) => erreurs.push(format!("pause de {} : {e}", c.nom)),
                    }
                }
            }
            Err(e) => erreurs.push(format!("conteneurs du volume : {e}")),
        }
    }
    let r = if erreurs.is_empty() {
        archiver(state, dossier, &v.nom, &fichier).await
    } else {
        Err(erreurs.join(" ; "))
    };
    let mut reprises = vec![];
    for c in &en_pause {
        if let Err(e) = state.moteur().reprendre(&c.id).await {
            tracing::error!(
                "{} non repris après la sauvegarde de {} : {e}",
                c.nom,
                v.nom
            );
            reprises.push(format!("reprise de {} : {e}", c.nom));
        }
    }
    r?;
    if !reprises.is_empty() {
        return Err(reprises.join(" ; "));
    }
    present(dossier.join(fichier)).await
}

pub async fn vider_et_extraire(
    state: &AppState,
    dossier: &Path,
    nom: &str,
    fichier: &str,
    vider: bool,
) -> Res<()> {
    if vider {
        executer(
            state,
            Ephemere {
                image: IMAGE_OUTILS,
                commande: vec![
                    "find".into(),
                    POINT_VOLUME.into(),
                    "-mindepth".into(),
                    "1".into(),
                    "-delete".into(),
                ],
                env: vec![],
                montages: vec![volume(nom, false)],
                reseau: None,
                delai: DELAI_COPIE,
            },
        )
        .await?;
    }
    executer(
        state,
        Ephemere {
            image: IMAGE_OUTILS,
            commande: vec![
                "tar".into(),
                "-xpf".into(),
                dans_transit(fichier),
                "-C".into(),
                POINT_VOLUME.into(),
            ],
            env: vec![],
            montages: vec![transit(dossier), volume(nom, false)],
            reseau: None,
            delai: DELAI_COPIE,
        },
    )
    .await
    .map(|_| ())
}

pub async fn copier_etat(state: &AppState, dossier: &Path) -> Res<PathBuf> {
    let chemin = dossier.join(FICHIER_ETAT);
    effacer(&chemin).await;
    sqlx::query("VACUUM INTO ?")
        .bind(chemin.to_string_lossy().into_owned())
        .execute(state.base())
        .await
        .map_err(|e| format!("VACUUM INTO : {e}"))?;
    present(chemin).await
}
