use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::{AppHandle, State};

use super::moteur::{self, Paquet};
use super::{racine, telecharger, Avancement, Ia};

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum Mission {
    Audit,
    Web,
    Windows,
    Android,
    Serveur,
}

const COMMUN: &str = "Tu mènes une mission de sécurité offensive autorisée pour la personne qui utilise Estompe. \
Règles absolues : n'agis que sur le dossier et les cibles qu'elle a déclarés dans sa demande, et arrête-toi pour demander si une cible n'en fait pas partie. \
Aucune action destructrice : pas de déni de service, pas de suppression ni de modification de données réelles, pas de force brute massive, pas d'exfiltration au-delà de la preuve minimale. \
Outils de sécurité installés par Estompe et disponibles dans le PATH quand ils sont présents : gitleaks (secrets), trivy (vulnérabilités, configurations, images), osv-scanner (dépendances), nuclei (modèles de vulnérabilités web et réseau). Utilise aussi ce que la machine possède déjà et vérifie qu'un outil existe avant de compter dessus. \
Note chaque commande lancée avec son heure. \
Chaque tentative réussie est suivie, dans ta réponse, d'une fiche de reproduction : titre, gravité (critique, élevée, moyenne, faible, info) avec un score CVSS 3.1 et son vecteur, cible exacte, prérequis, étapes numérotées avec les commandes ou requêtes exactes à copier, résultat observé (extrait de sortie), impact, correction proposée. Une tentative échouée est seulement listée. \
Termine par un rapport Markdown : synthèse, périmètre, méthode, tableau des failles par gravité, fiches de reproduction, recommandations par priorité. \
N'écris aucun fichier hors d'un sous-dossier estompe-securite/ du projet et ne modifie pas le code sauf si on te le demande.";

pub fn consigne(m: Mission) -> String {
    let propre = match m {
        Mission::Audit => "Mission : audit de code du dossier du projet. Cartographie le code, les points d'entrée et les frontières de confiance ; cherche injections, contrôle d'accès, authentification, cryptographie, désérialisation, traversée de chemins, SSRF, secrets (gitleaks detect), dépendances vulnérables (osv-scanner scan source -r ., trivy fs .) et erreurs de configuration. Une faille n'est réussie que si tu la démontres (test, requête ou script de preuve dans estompe-securite/).",
        Mission::Web => "Mission : test d'intrusion d'une application web. Reconnaissance (en-têtes, technologies, routes, robots.txt, JavaScript), puis OWASP Top 10 et ASVS : authentification et sessions, contrôle d'accès (IDOR), injections, XSS, CSRF, SSRF, téléversements, configuration TLS et en-têtes, nuclei sur la cible avec un débit limité (-rl 20).",
        Mission::Windows => "Mission : test d'intrusion d'une application ou d'un poste Windows. Binaires et signatures, droits sur les dossiers d'installation, services et tâches planifiées, chemins non protégés, DLL chargées depuis des dossiers inscriptibles, clés de registre, secrets en clair, canaux de mise à jour, ports en écoute et IPC, élévation de privilèges locale.",
        Mission::Android => "Mission : test d'intrusion d'une application Android (APK fournie ou installée, adb si présent). Manifeste (composants exportés, permissions, debuggable, allowBackup, network security config), stockage local, secrets dans le code et les ressources, WebView, liens profonds, échanges réseau et épinglage de certificats, API côté serveur appelées par l'app.",
        Mission::Serveur => "Mission : test d'intrusion d'un serveur. Ports et services exposés, versions et CVE connues (nuclei, trivy pour les images), configuration TLS et SSH, services d'administration, authentification par défaut, en-têtes et pages d'erreur, conteneurs et droits, journalisation.",
    };
    format!("{COMMUN}\n\n{propre}")
}

#[cfg(all(windows, target_arch = "x86_64"))]
pub const OUTILS: &[Paquet] = &[
    Paquet {
        version: "8.30.1",
        dossier: "gitleaks-8.30.1",
        url: "https://github.com/gitleaks/gitleaks/releases/download/v8.30.1/gitleaks_8.30.1_windows_x64.zip",
        sha256: "d29144deff3a68aa93ced33dddf84b7fdc26070add4aa0f4513094c8332afc4e",
        executable: "gitleaks.exe",
    },
    Paquet {
        version: "0.77.0",
        dossier: "trivy-0.77.0",
        url: "https://github.com/aquasecurity/trivy/releases/download/v0.77.0/trivy_0.77.0_windows-64bit.zip",
        sha256: "a9edb7f1fa8cc1617368dc9012a949448f37e0649f3995028bf15d0915115ceb",
        executable: "trivy.exe",
    },
    Paquet {
        version: "2.8.0",
        dossier: "osv-scanner-2.8.0",
        url: "https://github.com/google/osv-scanner/releases/download/v2.8.0/osv-scanner_windows_amd64.exe",
        sha256: "ab2fb619a98d3288f99d275e4076054abf70d0acdc79b27a88c083533d2aed47",
        executable: "osv-scanner.exe",
    },
    Paquet {
        version: "3.11.1",
        dossier: "nuclei-3.11.1",
        url: "https://github.com/projectdiscovery/nuclei/releases/download/v3.11.1/nuclei_3.11.1_windows_amd64.zip",
        sha256: "bb6cb9ff8939b753f6fcab06fd30a15f5bc61d8382a597871334c007a85ff9d2",
        executable: "nuclei.exe",
    },
];

#[cfg(not(all(windows, target_arch = "x86_64")))]
pub const OUTILS: &[Paquet] = &[];

fn installe(racine: &Path, p: &Paquet) -> bool {
    moteur::executable(racine, p).is_file()
}

pub fn path_avec_outils(racine: &Path) -> Option<OsString> {
    let dossiers: Vec<PathBuf> = OUTILS.iter().filter(|p| installe(racine, p)).map(|p| racine.join("moteurs").join(p.dossier)).collect();
    if dossiers.is_empty() {
        return None;
    }
    let existant = std::env::var_os("PATH").unwrap_or_default();
    std::env::join_paths(dossiers.into_iter().chain(std::env::split_paths(&existant))).ok()
}

fn installer_outil(racine: &Path, p: &Paquet, donnees: &[u8]) -> Result<(), String> {
    if !p.url.ends_with(".exe") {
        return moteur::installer_archive(racine, p, donnees);
    }
    moteur::verifier(donnees, p.sha256)?;
    let dossier = racine.join("moteurs").join(p.dossier);
    let partiel = dossier.with_extension("partiel");
    let _ = fs::remove_dir_all(&partiel);
    fs::create_dir_all(&partiel).map_err(|e| e.to_string())?;
    fs::write(partiel.join(p.executable), donnees).map_err(|e| e.to_string())?;
    let _ = fs::remove_dir_all(&dossier);
    fs::rename(&partiel, &dossier).map_err(|e| e.to_string())
}

#[derive(Serialize)]
pub struct EtatOutil {
    nom: &'static str,
    version: &'static str,
    installe: bool,
}

fn nom(p: &Paquet) -> &'static str {
    p.executable.trim_end_matches(".exe")
}

#[tauri::command]
pub async fn securite_etat(app: AppHandle, ia: State<'_, Ia>) -> Result<Vec<EtatOutil>, String> {
    ia.cle()?;
    let r = racine(&app)?;
    Ok(OUTILS.iter().map(|p| EtatOutil { nom: nom(p), version: p.version, installe: installe(&r, p) }).collect())
}

#[tauri::command]
pub async fn securite_installer(app: AppHandle, ia: State<'_, Ia>, canal: Channel<Avancement>) -> Result<(), String> {
    ia.cle()?;
    let r = racine(&app)?;
    for p in OUTILS.iter().filter(|p| !installe(&r, p)) {
        let id = format!("securite-{}", p.dossier);
        let annule = ia.annulation(&id);
        let mut donnees = Vec::new();
        let resultat = telecharger(
            p.url,
            |m| {
                donnees.extend_from_slice(m);
                Ok(())
            },
            &annule,
            &canal,
        )
        .await;
        ia.terminer(&id);
        resultat.map_err(|e| format!("{} : {e}", nom(p)))?;
        let r2 = r.clone();
        tauri::async_runtime::spawn_blocking(move || installer_outil(&r2, p, &donnees)).await.map_err(|e| e.to_string())?.map_err(|e| format!("{} : {e}", nom(p)))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consigne_impose_perimetre_et_reproduction() {
        for m in [Mission::Audit, Mission::Web, Mission::Windows, Mission::Android, Mission::Serveur] {
            let c = consigne(m);
            assert!(c.contains("fiche de reproduction") && c.contains("déclarés") && c.contains("Mission :"));
        }
        assert_eq!(serde_json::from_str::<Mission>("\"serveur\"").unwrap(), Mission::Serveur);
        assert!(serde_json::from_str::<Mission>("\"autre\"").is_err());
    }

    #[test]
    fn installe_un_executable_seul_verifie() {
        let dossier = std::env::temp_dir().join(format!("estompe-securite-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dossier);
        let donnees = b"MZ outil";
        let somme = format!("{:x}", <sha2::Sha256 as sha2::Digest>::digest(donnees));
        let somme: &'static str = Box::leak(somme.into_boxed_str());
        let p = Paquet { version: "1", dossier: "outil-1", url: "https://exemple/outil.exe", sha256: somme, executable: "outil.exe" };
        assert!(installer_outil(&dossier, &Paquet { sha256: "00", ..p }, donnees).is_err());
        installer_outil(&dossier, &p, donnees).unwrap();
        assert_eq!(fs::read(dossier.join("moteurs/outil-1/outil.exe")).unwrap(), donnees);
        let _ = fs::remove_dir_all(&dossier);
    }
}
