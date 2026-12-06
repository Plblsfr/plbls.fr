use std::collections::HashMap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{Emitter, State};

pub const ANNULE: &str = "annulé";
const INTERDITS: [char; 9] = ['\\', '/', ':', '*', '?', '"', '<', '>', '|'];
const RESERVES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];
const INTERVALLE: Duration = Duration::from_millis(250);

pub fn nom_propre(nom: &str) -> String {
    let remplace: String = nom.chars().map(|c| if INTERDITS.contains(&c) || c.is_control() { '_' } else { c }).collect();
    let coupe: String = remplace.trim().trim_matches('.').trim().chars().take(150).collect();
    let coupe = coupe.trim_end_matches(['.', ' ']).to_string();
    if coupe.is_empty() {
        return "fichier".into();
    }
    let racine = coupe.split('.').next().unwrap_or_default().trim().to_ascii_uppercase();
    if RESERVES.contains(&racine.as_str()) {
        format!("_{coupe}")
    } else {
        coupe
    }
}

pub fn chemin_libre(dossier: &Path, nom: &str) -> PathBuf {
    let candidat = dossier.join(nom);
    if !candidat.exists() {
        return candidat;
    }
    let (racine, extension) = match nom.rfind('.') {
        Some(i) if i > 0 => (&nom[..i], &nom[i..]),
        _ => (nom, ""),
    };
    (1..10_000).map(|n| dossier.join(format!("{racine} ({n}){extension}"))).find(|c| !c.exists()).unwrap_or(candidat)
}

fn chemin_partiel(chemin: &Path) -> PathBuf {
    let mut nom = chemin.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    nom.push(".partiel");
    chemin.with_file_name(nom)
}

#[derive(Default)]
struct Etat {
    suivant: u64,
    destinations: HashMap<String, PathBuf>,
    annulations: HashMap<String, Arc<AtomicBool>>,
}

#[derive(Default)]
pub struct Telechargements(Mutex<Etat>);

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Destination {
    pub id: String,
    pub chemin: String,
}

#[derive(Serialize, Clone)]
struct Avancement<'a> {
    id: &'a str,
    recu: u64,
    total: Option<u64>,
}

impl Telechargements {
    pub fn reserver(&self, chemin: PathBuf) -> Destination {
        let mut etat = self.0.lock().unwrap_or_else(|e| e.into_inner());
        etat.suivant += 1;
        let id = format!("t{}", etat.suivant);
        let lu = chemin.to_string_lossy().into_owned();
        etat.destinations.insert(id.clone(), chemin);
        Destination { id, chemin: lu }
    }

    fn prendre(&self, id: &str) -> Result<(PathBuf, Arc<AtomicBool>), String> {
        let mut etat = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let chemin = etat.destinations.remove(id).ok_or("destination inconnue")?;
        let annule = Arc::new(AtomicBool::new(false));
        etat.annulations.insert(id.to_string(), annule.clone());
        Ok((chemin, annule))
    }

    fn terminer(&self, id: &str) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).annulations.remove(id);
    }

    pub fn annuler(&self, id: &str) {
        let mut etat = self.0.lock().unwrap_or_else(|e| e.into_inner());
        etat.destinations.remove(id);
        if let Some(a) = etat.annulations.get(id) {
            a.store(true, Ordering::Relaxed);
        }
    }
}

fn ecrire_tout(chemin: &Path, octets: &[u8]) -> Result<(), String> {
    let partiel = chemin_partiel(chemin);
    let resultat = std::fs::write(&partiel, octets).and_then(|_| std::fs::rename(&partiel, chemin)).map_err(|e| e.to_string());
    if resultat.is_err() {
        let _ = std::fs::remove_file(&partiel);
    }
    resultat
}

pub async fn telecharger_vers(client: &reqwest::Client, url: &str, chemin: &Path, annule: &AtomicBool, mut avancer: impl FnMut(u64, Option<u64>)) -> Result<(), String> {
    let adresse = reqwest::Url::parse(url).map_err(|e| e.to_string())?;
    if !matches!(adresse.scheme(), "https" | "http") {
        return Err("adresse non autorisée".into());
    }
    let mut reponse = client.get(adresse).send().await.map_err(|e| e.to_string())?;
    if !reponse.status().is_success() {
        return Err(format!("le serveur répond {}", reponse.status().as_u16()));
    }
    let total = reponse.content_length();
    let partiel = chemin_partiel(chemin);
    let resultat = async {
        let mut fichier = BufWriter::new(File::create(&partiel).map_err(|e| e.to_string())?);
        let mut recu = 0u64;
        let mut dernier = Instant::now();
        avancer(0, total);
        while let Some(morceau) = reponse.chunk().await.map_err(|e| e.to_string())? {
            if annule.load(Ordering::Relaxed) {
                return Err(ANNULE.to_string());
            }
            fichier.write_all(&morceau).map_err(|e| e.to_string())?;
            recu += morceau.len() as u64;
            if dernier.elapsed() >= INTERVALLE {
                avancer(recu, total);
                dernier = Instant::now();
            }
        }
        if annule.load(Ordering::Relaxed) {
            return Err(ANNULE.to_string());
        }
        fichier.into_inner().map_err(|e| e.to_string())?.sync_all().map_err(|e| e.to_string())?;
        std::fs::rename(&partiel, chemin).map_err(|e| e.to_string())?;
        avancer(recu, total.or(Some(recu)));
        Ok(())
    }
    .await;
    if resultat.is_err() {
        let _ = std::fs::remove_file(&partiel);
    }
    resultat
}

#[tauri::command]
pub async fn telechargement_lancer(app: tauri::AppHandle, state: State<'_, Telechargements>, id: String, url: String) -> Result<(), String> {
    let (chemin, annule) = state.prendre(&id)?;
    let resultat = match crate::commands::client() {
        Ok(client) => telecharger_vers(&client, &url, &chemin, &annule, |recu, total| {
            let _ = app.emit("telechargement", Avancement { id: &id, recu, total });
        })
        .await,
        Err(e) => Err(e),
    };
    state.terminer(&id);
    resultat
}

#[tauri::command]
pub fn telechargement_ecrire(state: State<'_, Telechargements>, request: tauri::ipc::Request<'_>) -> Result<(), String> {
    let tauri::ipc::InvokeBody::Raw(octets) = request.body() else { return Err("octets attendus".into()) };
    let id = request.headers().get("x-telechargement").and_then(|v| v.to_str().ok()).ok_or("destination absente")?;
    let (chemin, _) = state.prendre(id)?;
    let resultat = ecrire_tout(&chemin, octets);
    state.terminer(id);
    resultat
}

#[tauri::command]
pub fn telechargement_annuler(state: State<'_, Telechargements>, id: String) {
    state.annuler(&id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::net::TcpListener;

    fn dossier_temporaire(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("estompe-telechargements-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn serveur(statut: &'static str, morceaux: Vec<Vec<u8>>) -> String {
        let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
        let adresse = format!("http://{}/fichier", ecoute.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut flux, _) = ecoute.accept().unwrap();
            let mut tampon = [0u8; 4096];
            let _ = flux.read(&mut tampon);
            let total: usize = morceaux.iter().map(Vec::len).sum();
            let _ = write!(flux, "HTTP/1.1 {statut}\r\nContent-Length: {total}\r\nConnection: close\r\n\r\n");
            for m in morceaux {
                let _ = flux.write_all(&m);
                let _ = flux.flush();
            }
        });
        adresse
    }

    #[test]
    fn nom_sans_caracteres_interdits() {
        assert_eq!(nom_propre("Film: la suite / 2?.mkv"), "Film_ la suite _ 2_.mkv");
        assert_eq!(nom_propre("  ..  "), "fichier");
        assert_eq!(nom_propre("con.txt"), "_con.txt");
        assert_eq!(nom_propre("note."), "note");
        assert_eq!(nom_propre(&"a".repeat(300)).len(), 150);
    }

    #[test]
    fn chemin_libre_ne_remplace_jamais_un_fichier() {
        let d = dossier_temporaire("libre");
        assert_eq!(chemin_libre(&d, "film.mkv"), d.join("film.mkv"));
        std::fs::write(d.join("film.mkv"), b"x").unwrap();
        assert_eq!(chemin_libre(&d, "film.mkv"), d.join("film (1).mkv"));
        std::fs::write(d.join("film (1).mkv"), b"x").unwrap();
        assert_eq!(chemin_libre(&d, "film.mkv"), d.join("film (2).mkv"));
        std::fs::write(d.join("journal"), b"x").unwrap();
        assert_eq!(chemin_libre(&d, "journal"), d.join("journal (1)"));
    }

    #[test]
    fn une_destination_ne_sert_qu_une_fois() {
        let t = Telechargements::default();
        let d = t.reserver(PathBuf::from("/tmp/a.txt"));
        assert!(t.prendre(&d.id).is_ok());
        assert_eq!(t.prendre(&d.id).unwrap_err(), "destination inconnue");
        let annulee = t.reserver(PathBuf::from("/tmp/b.txt"));
        t.annuler(&annulee.id);
        assert!(t.prendre(&annulee.id).is_err());
    }

    #[test]
    fn telecharge_le_fichier_et_rend_l_avancement() {
        let d = dossier_temporaire("complet");
        let url = serveur("200 OK", vec![b"bonjour ".to_vec(), b"le monde".to_vec()]);
        let chemin = d.join("salut.txt");
        let mut etapes = Vec::new();
        tauri::async_runtime::block_on(telecharger_vers(&reqwest::Client::new(), &url, &chemin, &AtomicBool::new(false), |r, t| etapes.push((r, t)))).unwrap();
        assert_eq!(std::fs::read(&chemin).unwrap(), b"bonjour le monde");
        assert_eq!(etapes.first(), Some(&(0, Some(16))));
        assert_eq!(etapes.last(), Some(&(16, Some(16))));
        assert!(!chemin_partiel(&chemin).exists());
    }

    #[test]
    fn annuler_supprime_le_fichier_partiel() {
        let d = dossier_temporaire("annule");
        let url = serveur("200 OK", vec![b"abc".to_vec()]);
        let chemin = d.join("film.mkv");
        let r = tauri::async_runtime::block_on(telecharger_vers(&reqwest::Client::new(), &url, &chemin, &AtomicBool::new(true), |_, _| {}));
        assert_eq!(r.unwrap_err(), ANNULE);
        assert!(!chemin.exists());
        assert!(!chemin_partiel(&chemin).exists());
    }

    #[test]
    fn une_erreur_du_serveur_ne_cree_aucun_fichier() {
        let d = dossier_temporaire("erreur");
        let url = serveur("404 Not Found", vec![b"absent".to_vec()]);
        let chemin = d.join("film.mkv");
        let r = tauri::async_runtime::block_on(telecharger_vers(&reqwest::Client::new(), &url, &chemin, &AtomicBool::new(false), |_, _| {}));
        assert_eq!(r.unwrap_err(), "le serveur répond 404");
        assert!(!chemin.exists());
    }

    #[test]
    fn seules_les_adresses_web_sont_acceptees() {
        let r = tauri::async_runtime::block_on(telecharger_vers(&reqwest::Client::new(), "file:///etc/passwd", Path::new("/tmp/x"), &AtomicBool::new(false), |_, _| {}));
        assert_eq!(r.unwrap_err(), "adresse non autorisée");
    }

    #[test]
    fn ecrire_tout_remplace_le_fichier_choisi() {
        let d = dossier_temporaire("ecrire");
        let chemin = d.join("note.md");
        std::fs::write(&chemin, b"ancien").unwrap();
        ecrire_tout(&chemin, b"nouveau").unwrap();
        assert_eq!(std::fs::read(&chemin).unwrap(), b"nouveau");
        assert!(!chemin_partiel(&chemin).exists());
    }
}
