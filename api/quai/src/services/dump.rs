use std::{
    io::{Read, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use axum::{
    body::Body,
    extract::{Path as Chemin, Query, State},
    http::StatusCode,
};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use super::depot;
use crate::{
    etat::AppState,
    garde::Personne,
    http::{Erreur, Reponse, ok},
    journal,
    moteur::{Montage, TypeMontage},
};

pub const DOSSIER_CIBLE: &str = "/quai-init";
pub const SCRIPT_CIBLE: &str = "/docker-entrypoint-initdb.d/00-quai-dump.sh";
const META: &str = "meta.json";
const SCRIPT: &str = "init.sh";
const ENTETE: usize = 64 * 1024;
const NOM_MAX: usize = 255;
static COMPTEUR: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Sql,
    Gzip,
}

impl Format {
    fn depuis_entete(octets: &[u8]) -> Self {
        if octets.starts_with(&[0x1f, 0x8b]) {
            Format::Gzip
        } else {
            Format::Sql
        }
    }

    pub fn fichier(self) -> &'static str {
        match self {
            Format::Sql => "dump.sql",
            Format::Gzip => "dump.sql.gz",
        }
    }

    fn lecteur(self) -> &'static str {
        match self {
            Format::Sql => "cat",
            Format::Gzip => "gzip -dc",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meta {
    pub filename: String,
    pub format: Format,
    pub size: u64,
    pub sha256: String,
    pub uploaded_at: String,
    pub uploaded_by: String,
}

fn dossier(racine: &Path, service: &str) -> PathBuf {
    racine.join(service)
}

pub fn lire(racine: &Path, service: &str) -> std::io::Result<Option<Meta>> {
    match std::fs::read(dossier(racine, service).join(META)) {
        Ok(o) => serde_json::from_slice(&o)
            .map(Some)
            .map_err(std::io::Error::other),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn script(f: Format) -> String {
    format!(
        "#!/bin/sh\n\
         set -eu\n\
         (set -o pipefail) 2>/dev/null && set -o pipefail\n\
         utilisateur=\"${{POSTGRES_USER:-postgres}}\"\n\
         echo \"quai : restauration du dump d'initialisation\"\n\
         {lecteur} {DOSSIER_CIBLE}/{fichier} \\\n\
         \x20 | sed -e \"/^CREATE ROLE \\\"\\{{0,1\\}}$utilisateur\\\"\\{{0,1\\}};\\$/d\" \\\n\
         \x20 | psql -v ON_ERROR_STOP=1 --no-psqlrc --no-password --username \"$utilisateur\" --dbname postgres\n",
        lecteur = f.lecteur(),
        fichier = f.fichier(),
    )
}

fn ecrire_script(d: &Path, f: Format) -> std::io::Result<PathBuf> {
    let chemin = d.join(SCRIPT);
    let contenu = script(f);
    if std::fs::read_to_string(&chemin).is_ok_and(|c| c == contenu) {
        return Ok(chemin);
    }
    let temp = d.join(format!(".{SCRIPT}.tmp"));
    let _ = std::fs::remove_file(&temp);
    let mut s = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)?;
    s.write_all(contenu.as_bytes())?;
    s.set_permissions(std::fs::Permissions::from_mode(0o555))?;
    s.sync_all()?;
    std::fs::rename(&temp, &chemin)?;
    Ok(chemin)
}

pub fn montages(racine: &Path, service: &str) -> std::io::Result<Vec<Montage>> {
    let Some(m) = lire(racine, service)? else {
        return Ok(vec![]);
    };
    let d = dossier(racine, service);
    let dump = d.join(m.format.fichier());
    if !dump.is_file() {
        return Ok(vec![]);
    }
    let script = ecrire_script(&d, m.format)?;
    Ok(vec![
        Montage {
            genre: TypeMontage::Hote,
            source: dump.to_string_lossy().into_owned(),
            cible: format!("{DOSSIER_CIBLE}/{}", m.format.fichier()),
            lecture_seule: true,
        },
        Montage {
            genre: TypeMontage::Hote,
            source: script.to_string_lossy().into_owned(),
            cible: SCRIPT_CIBLE.into(),
            lecture_seule: true,
        },
    ])
}

pub fn retirer(racine: &Path, service: &str) -> std::io::Result<bool> {
    match std::fs::remove_dir_all(dossier(racine, service)) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

pub fn verifier(chemin: &Path, f: Format) -> Result<(), String> {
    let fichier = std::fs::File::open(chemin).map_err(|e| format!("dump illisible : {e}"))?;
    let mut entete = Vec::with_capacity(ENTETE);
    match f {
        Format::Sql => {
            fichier
                .take(ENTETE as u64)
                .read_to_end(&mut entete)
                .map_err(|e| format!("dump illisible : {e}"))?;
        }
        Format::Gzip => {
            let mut g = flate2::read::MultiGzDecoder::new(std::io::BufReader::new(fichier));
            let mut tampon = vec![0u8; ENTETE];
            loop {
                let n = g
                    .read(&mut tampon)
                    .map_err(|e| format!("gzip illisible ou tronqué : {e}"))?;
                if n == 0 {
                    break;
                }
                if entete.len() < ENTETE {
                    let reste = (ENTETE - entete.len()).min(n);
                    entete.extend_from_slice(&tampon[..reste]);
                }
            }
        }
    }
    if entete.starts_with(b"PGDMP") {
        return Err("format custom de pg_dump (-Fc) : envoyer un dump SQL (pg_dumpall, ou pg_dump sans -Fc), éventuellement compressé en gzip".into());
    }
    if entete.is_empty() {
        return Err("dump vide".into());
    }
    if entete.contains(&0) || std::str::from_utf8(&entete).is_err_and(|e| e.error_len().is_some()) {
        return Err(
            "le dump n'est pas du SQL (fichier binaire) : pg_dumpall ou pg_dump au format texte"
                .into(),
        );
    }
    Ok(())
}

fn nom_affiche(n: Option<&str>) -> String {
    let propre: String = n
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control() && *c != '/' && *c != '\\')
        .take(NOM_MAX)
        .collect();
    let propre = propre.trim().to_string();
    if propre.is_empty() {
        "dump.sql".into()
    } else {
        propre
    }
}

fn creer_dossier(d: &Path) -> std::io::Result<()> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(d)
}

fn trop_gros(max: u64) -> Erreur {
    Erreur::new(
        StatusCode::PAYLOAD_TOO_LARGE,
        "too_large",
        format!(
            "dump de {} Mio au plus (QUAI_DUMP_MAX_MIB)",
            max / (1024 * 1024)
        ),
    )
}

fn echec_disque(e: std::io::Error) -> Erreur {
    tracing::error!("dump d'initialisation non écrit : {e}");
    Erreur::interne()
}

async fn recevoir(
    racine: &Path,
    service: &str,
    max: u64,
    corps: Body,
) -> Result<(PathBuf, Format, u64, String), Erreur> {
    let d = dossier(racine, service);
    creer_dossier(&d).map_err(echec_disque)?;
    let temp = d.join(format!(
        ".envoi-{}-{}.tmp",
        std::process::id(),
        COMPTEUR.fetch_add(1, Ordering::Relaxed)
    ));
    let r = async {
        let mut sortie = tokio::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp)
            .await
            .map_err(echec_disque)?;
        let mut flux = corps.into_data_stream();
        let mut taille: u64 = 0;
        let mut hache = Sha256::new();
        let mut format = None;
        while let Some(morceau) = flux.next().await {
            let morceau =
                morceau.map_err(|e| Erreur::invalide(format!("envoi interrompu : {e}")))?;
            if morceau.is_empty() {
                continue;
            }
            taille += morceau.len() as u64;
            if taille > max {
                return Err(trop_gros(max));
            }
            format.get_or_insert_with(|| Format::depuis_entete(&morceau));
            hache.update(&morceau);
            sortie.write_all(&morceau).await.map_err(echec_disque)?;
        }
        sortie.sync_all().await.map_err(echec_disque)?;
        let format = format.ok_or_else(|| Erreur::invalide("dump vide"))?;
        let chemin = temp.clone();
        tokio::task::spawn_blocking(move || verifier(&chemin, format))
            .await
            .map_err(|_| Erreur::interne())?
            .map_err(Erreur::invalide)?;
        let empreinte: String = hache
            .finalize()
            .iter()
            .map(|o| format!("{o:02x}"))
            .collect();
        Ok((temp.clone(), format, taille, empreinte))
    }
    .await;
    if r.is_err() {
        let _ = tokio::fs::remove_file(&temp).await;
    }
    r
}

fn installer(racine: &Path, service: &str, temp: &Path, meta: &Meta) -> std::io::Result<()> {
    let d = dossier(racine, service);
    for f in [Format::Sql, Format::Gzip] {
        if f != meta.format {
            match std::fs::remove_file(d.join(f.fichier())) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
    }
    std::fs::set_permissions(temp, std::fs::Permissions::from_mode(0o444))?;
    std::fs::rename(temp, d.join(meta.format.fichier()))?;
    let temp_meta = d.join(format!(".{META}.tmp"));
    let _ = std::fs::remove_file(&temp_meta);
    let mut m = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp_meta)?;
    m.write_all(&serde_json::to_vec(meta).map_err(std::io::Error::other)?)?;
    m.sync_all()?;
    std::fs::rename(&temp_meta, d.join(META))?;
    ecrire_script(&d, meta.format)?;
    Ok(())
}

fn reponse(m: &Meta) -> serde_json::Value {
    json!({
        "filename": m.filename,
        "format": m.format,
        "size": m.size,
        "sha256": m.sha256,
        "uploaded_at": m.uploaded_at,
        "uploaded_by": m.uploaded_by,
        "mounted_at": format!("{DOSSIER_CIBLE}/{}", m.format.fichier()),
        "script": SCRIPT_CIBLE,
    })
}

#[derive(Deserialize)]
pub struct Parametres {
    filename: Option<String>,
}

pub async fn envoyer(
    State(state): State<AppState>,
    p: Personne,
    Chemin(nom): Chemin<String>,
    Query(q): Query<Parametres>,
    corps: Body,
) -> Reponse {
    let racine = state.config().dossier_dumps.clone();
    let max = state.config().dump_max_octets;
    let filename = nom_affiche(q.filename.as_deref());
    let r = async {
        depot::exiger(state.base(), &nom).await?;
        let (temp, format, size, sha256) = recevoir(&racine, &nom, max, corps).await?;
        let meta = Meta {
            filename: filename.clone(),
            format,
            size,
            sha256,
            uploaded_at: chrono::Utc::now().to_rfc3339(),
            uploaded_by: p.identite.nom.clone(),
        };
        if let Err(e) = installer(&racine, &nom, &temp, &meta) {
            let _ = std::fs::remove_file(&temp);
            return Err(echec_disque(e));
        }
        Ok(meta)
    }
    .await;
    journal::noter(
        state.base(),
        &p,
        "service.init_dump",
        &format!("service:{nom}"),
        json!({ "filename": filename, "size": r.as_ref().ok().map(|m| m.size) }),
        &r,
    )
    .await;
    Ok(ok(&reponse(&r?)))
}

pub async fn consulter(State(state): State<AppState>, Chemin(nom): Chemin<String>) -> Reponse {
    depot::exiger(state.base(), &nom).await?;
    match lire(&state.config().dossier_dumps, &nom).map_err(echec_disque)? {
        Some(m) => Ok(ok(&reponse(&m))),
        None => Err(Erreur::introuvable(format!(
            "{nom} n'a pas de dump d'initialisation"
        ))),
    }
}

pub async fn supprimer(
    State(state): State<AppState>,
    p: Personne,
    Chemin(nom): Chemin<String>,
) -> Reponse {
    let r = async {
        depot::exiger(state.base(), &nom).await?;
        if retirer(&state.config().dossier_dumps, &nom).map_err(echec_disque)? {
            Ok(())
        } else {
            Err(Erreur::introuvable(format!(
                "{nom} n'a pas de dump d'initialisation"
            )))
        }
    }
    .await;
    journal::noter(
        state.base(),
        &p,
        "service.init_dump.delete",
        &format!("service:{nom}"),
        json!({}),
        &r,
    )
    .await;
    r?;
    Ok(crate::http::sans_contenu())
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::MetadataExt;

    use super::*;

    fn gzip(t: &[u8]) -> Vec<u8> {
        let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        e.write_all(t).unwrap();
        e.finish().unwrap()
    }

    fn ecrire(d: &Path, nom: &str, o: &[u8]) -> PathBuf {
        let c = d.join(nom);
        std::fs::write(&c, o).unwrap();
        c
    }

    #[test]
    fn verifie_le_contenu_du_dump() {
        let d = tempfile::tempdir().unwrap();
        let sql = b"CREATE ROLE postgres;\nCREATE DATABASE app;\n";
        assert_eq!(Format::depuis_entete(sql), Format::Sql);
        assert!(verifier(&ecrire(d.path(), "a.sql", sql), Format::Sql).is_ok());
        let gz = gzip(sql);
        assert_eq!(Format::depuis_entete(&gz), Format::Gzip);
        assert!(verifier(&ecrire(d.path(), "a.gz", &gz), Format::Gzip).is_ok());
        let tronque = &gz[..gz.len() - 6];
        assert!(
            verifier(&ecrire(d.path(), "t.gz", tronque), Format::Gzip)
                .unwrap_err()
                .contains("gzip")
        );
        let custom = verifier(&ecrire(d.path(), "c", b"PGDMP\x01\x0e\x00"), Format::Sql);
        assert!(custom.unwrap_err().contains("-Fc"));
        let custom_gz = verifier(&ecrire(d.path(), "c.gz", &gzip(b"PGDMP\x01")), Format::Gzip);
        assert!(custom_gz.unwrap_err().contains("-Fc"));
        assert!(
            verifier(&ecrire(d.path(), "b", &[0x89, b'P', 0, 1]), Format::Sql)
                .unwrap_err()
                .contains("binaire")
        );
        assert!(verifier(&ecrire(d.path(), "v", b""), Format::Sql).is_err());
        let mut coupe = b"a".to_vec();
        coupe.extend("é".repeat(ENTETE).bytes());
        assert!(verifier(&ecrire(d.path(), "u", &coupe), Format::Sql).is_ok());
    }

    #[test]
    fn script_retire_le_role_du_superutilisateur_et_lit_le_bon_format() {
        let s = script(Format::Gzip);
        assert!(s.starts_with("#!/bin/sh\nset -eu\n"));
        assert!(s.contains("gzip -dc /quai-init/dump.sql.gz"));
        assert!(
            s.contains(r#"sed -e "/^CREATE ROLE \"\{0,1\}$utilisateur\"\{0,1\};\$/d""#),
            "{s}"
        );
        assert!(s.contains("psql -v ON_ERROR_STOP=1"));
        assert!(script(Format::Sql).contains("cat /quai-init/dump.sql \\"));
    }

    #[test]
    fn installe_monte_puis_retire() {
        let racine = tempfile::tempdir().unwrap();
        assert!(montages(racine.path(), "pg").unwrap().is_empty());
        let d = dossier(racine.path(), "pg");
        creer_dossier(&d).unwrap();
        let meta = |f| Meta {
            filename: "prod.sql".into(),
            format: f,
            size: 10,
            sha256: "x".into(),
            uploaded_at: "t".into(),
            uploaded_by: "moi".into(),
        };
        let temp = ecrire(&d, ".t1", b"SELECT 1;");
        installer(racine.path(), "pg", &temp, &meta(Format::Sql)).unwrap();
        assert_eq!(lire(racine.path(), "pg").unwrap(), Some(meta(Format::Sql)));
        let m = montages(racine.path(), "pg").unwrap();
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].cible, "/quai-init/dump.sql");
        assert_eq!(m[1].cible, SCRIPT_CIBLE);
        assert!(
            m.iter()
                .all(|x| x.lecture_seule && x.genre == TypeMontage::Hote)
        );
        assert_eq!(
            std::fs::metadata(&m[0].source).unwrap().mode() & 0o777,
            0o444
        );
        assert_eq!(
            std::fs::metadata(&m[1].source).unwrap().mode() & 0o777,
            0o555
        );
        assert_eq!(
            std::fs::metadata(d.join(META)).unwrap().mode() & 0o777,
            0o600
        );
        assert_eq!(std::fs::metadata(&d).unwrap().mode() & 0o777, 0o700);
        let temp = ecrire(&d, ".t2", &gzip(b"SELECT 1;"));
        installer(racine.path(), "pg", &temp, &meta(Format::Gzip)).unwrap();
        assert!(!d.join("dump.sql").exists());
        let m = montages(racine.path(), "pg").unwrap();
        assert_eq!(m[0].cible, "/quai-init/dump.sql.gz");
        assert!(
            std::fs::read_to_string(&m[1].source)
                .unwrap()
                .contains("gzip -dc")
        );
        assert!(retirer(racine.path(), "pg").unwrap());
        assert!(!retirer(racine.path(), "pg").unwrap());
        assert!(montages(racine.path(), "pg").unwrap().is_empty());
    }

    #[test]
    fn nettoie_le_nom_affiche() {
        assert_eq!(nom_affiche(None), "dump.sql");
        assert_eq!(nom_affiche(Some("  ../prod\n.sql ")), "..prod.sql");
        assert_eq!(nom_affiche(Some(&"a".repeat(400))).len(), NOM_MAX);
    }
}
