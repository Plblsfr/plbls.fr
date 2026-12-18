use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::moteur::Genre;

pub const HF: &str = "https://huggingface.co";

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Modele {
    pub genre: Genre,
    pub fichier: String,
    pub taille: u64,
    pub projecteur: bool,
    pub manquantes: u32,
}

pub fn partie(nom: &str) -> Option<(&str, u32, u32)> {
    let base = nom.strip_suffix(".gguf")?;
    let (debut, total) = base.rsplit_once("-of-")?;
    let (prefixe, numero) = debut.rsplit_once('-')?;
    let chiffres = |t: &str| t.len() == 5 && t.bytes().all(|o| o.is_ascii_digit());
    if !chiffres(numero) || !chiffres(total) {
        return None;
    }
    let (n, t) = (numero.parse().ok()?, total.parse().ok()?);
    (n >= 1 && n <= t && t <= 999).then_some((prefixe, n, t))
}

pub fn parties(fichier: &str) -> Vec<String> {
    match partie(fichier) {
        Some((prefixe, 1, total)) => (1..=total).map(|n| format!("{prefixe}-{n:05}-of-{total:05}.gguf")).collect(),
        _ => vec![fichier.to_string()],
    }
}

pub fn dossier(racine: &Path, genre: Genre) -> PathBuf {
    racine.join("modeles").join(match genre {
        Genre::Texte => "texte",
        Genre::Images => "images",
        Genre::Loras => "loras",
        Genre::Videos => "videos",
    })
}

pub fn extension_acceptee(genre: Genre, nom: &str) -> bool {
    let nom = nom.to_ascii_lowercase();
    match genre {
        Genre::Texte => nom.ends_with(".gguf"),
        Genre::Images => [".gguf", ".safetensors", ".ckpt"].iter().any(|e| nom.ends_with(e)),
        Genre::Videos => [".gguf", ".safetensors"].iter().any(|e| nom.ends_with(e)),
        Genre::Loras => [".safetensors", ".ckpt"].iter().any(|e| nom.ends_with(e)),
    }
}

pub fn est_projecteur(nom: &str) -> bool {
    nom.to_ascii_lowercase().contains("mmproj")
}

pub fn fichier_valide(genre: Genre, nom: &str) -> Result<(), String> {
    let ok = !nom.is_empty() && nom.len() <= 255 && !nom.contains(['/', '\\', ':', '<', '>']) && !nom.starts_with('.') && extension_acceptee(genre, nom);
    if ok {
        Ok(())
    } else {
        Err(format!("fichier de modèle refusé : {nom}"))
    }
}

pub fn chemin(racine: &Path, genre: Genre, fichier: &str) -> Result<PathBuf, String> {
    fichier_valide(genre, fichier)?;
    Ok(dossier(racine, genre).join(fichier))
}

pub fn nom_local(depot: &str, chemin: &str) -> String {
    let fichier = chemin.rsplit('/').next().unwrap_or(chemin);
    format!("{}--{fichier}", depot.replace('/', "__"))
}

pub fn lister(racine: &Path) -> Vec<Modele> {
    let mut sortie = Vec::new();
    for genre in [Genre::Texte, Genre::Images, Genre::Loras, Genre::Videos] {
        let Ok(entrees) = fs::read_dir(dossier(racine, genre)) else { continue };
        for e in entrees.flatten() {
            let Ok(fichier) = e.file_name().into_string() else { continue };
            let Ok(meta) = e.metadata() else { continue };
            if !meta.is_file() || fichier_valide(genre, &fichier).is_err() || partie(&fichier).is_some_and(|(_, n, _)| n > 1) {
                continue;
            }
            let (mut taille, mut manquantes) = (meta.len(), 0);
            for autre in parties(&fichier).iter().skip(1) {
                match fs::metadata(dossier(racine, genre).join(autre)) {
                    Ok(m) => taille += m.len(),
                    Err(_) => manquantes += 1,
                }
            }
            sortie.push(Modele { genre, projecteur: genre == Genre::Texte && est_projecteur(&fichier), fichier, taille, manquantes });
        }
    }
    sortie.sort_by_key(|m| m.fichier.to_lowercase());
    sortie
}

pub fn projecteur_associe(racine: &Path, fichier: &str) -> Option<String> {
    let depot = fichier.split_once("--")?.0;
    if depot == "import" {
        return None;
    }
    lister(racine).into_iter().find(|m| m.projecteur && m.fichier.split_once("--").map(|p| p.0) == Some(depot)).map(|m| m.fichier)
}

pub fn importer(racine: &Path, genre: Genre, source: &Path) -> Result<String, String> {
    let nom = source.file_name().and_then(|n| n.to_str()).ok_or("nom de fichier illisible")?;
    let fichier = format!("import--{nom}");
    let cible = chemin(racine, genre, &fichier)?;
    fs::create_dir_all(dossier(racine, genre)).map_err(|e| e.to_string())?;
    if cible.exists() {
        return Err("ce modèle est déjà importé".into());
    }
    if fs::hard_link(source, &cible).is_err() {
        let partiel = cible.with_extension("partiel");
        fs::copy(source, &partiel).map_err(|e| e.to_string())?;
        fs::rename(&partiel, &cible).map_err(|e| e.to_string())?;
    }
    Ok(fichier)
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Depot {
    pub id: String,
    pub telechargements: u64,
    pub aimes: u64,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct FichierHf {
    pub chemin: String,
    pub taille: Option<u64>,
    pub projecteur: bool,
    pub parties: u32,
    pub avis: Option<super::materiel::Avis>,
}

pub fn urls_recherche(genre: Genre, texte: &str) -> Vec<String> {
    let filtres: &[&str] = match genre {
        Genre::Texte => &["filter=gguf"],
        Genre::Images => &["pipeline_tag=text-to-image", "pipeline_tag=image-to-image"],
        Genre::Loras => &["filter=lora"],
        Genre::Videos => &["pipeline_tag=text-to-video", "pipeline_tag=image-to-video"],
    };
    let texte: String = texte.bytes().map(|o| if o.is_ascii_alphanumeric() || b"-_.".contains(&o) { (o as char).to_string() } else { format!("%{o:02X}") }).collect();
    filtres.iter().map(|f| format!("{HF}/api/models?search={texte}&{f}&sort=downloads&limit=30")).collect()
}

pub fn fusionner_depots(listes: Vec<Vec<Depot>>) -> Vec<Depot> {
    let mut tous: Vec<Depot> = listes.into_iter().flatten().collect();
    tous.sort_by(|a, b| b.telechargements.cmp(&a.telechargements).then(a.id.cmp(&b.id)));
    tous.dedup_by(|a, b| a.id == b.id);
    tous.truncate(30);
    tous
}

pub fn lire_depots(json: &serde_json::Value) -> Vec<Depot> {
    json.as_array()
        .map(|liste| {
            liste.iter().filter_map(|d| Some(Depot { id: d["id"].as_str()?.into(), telechargements: d["downloads"].as_u64().unwrap_or(0), aimes: d["likes"].as_u64().unwrap_or(0) })).collect()
        })
        .unwrap_or_default()
}

pub fn depot_valide(depot: &str) -> Result<(), String> {
    let mut parts = depot.split('/');
    let ok = matches!((parts.next(), parts.next(), parts.next()), (Some(a), Some(b), None) if [a, b].iter().all(|p| !p.is_empty() && *p != "." && *p != ".." && p.bytes().all(|o| o.is_ascii_alphanumeric() || b"-_.".contains(&o))));
    if ok {
        Ok(())
    } else {
        Err(format!("dépôt Hugging Face invalide : {depot}"))
    }
}

pub fn lire_fichiers(genre: Genre, json: &serde_json::Value) -> Vec<FichierHf> {
    let mut fichiers: Vec<FichierHf> = json["siblings"]
        .as_array()
        .map(|liste| {
            liste
                .iter()
                .filter_map(|f| {
                    let chemin = f["rfilename"].as_str()?;
                    extension_acceptee(genre, chemin).then(|| FichierHf { chemin: chemin.into(), taille: f["size"].as_u64(), projecteur: genre == Genre::Texte && est_projecteur(chemin), parties: 1, avis: None })
                })
                .collect()
        })
        .unwrap_or_default();
    let suites: Vec<(String, Option<u64>)> = fichiers.iter().filter(|f| partie(&f.chemin).is_some_and(|(_, n, _)| n > 1)).map(|f| (f.chemin.clone(), f.taille)).collect();
    fichiers.retain(|f| !partie(&f.chemin).is_some_and(|(_, n, _)| n > 1));
    for f in &mut fichiers {
        let Some((_, 1, total)) = partie(&f.chemin) else { continue };
        let autres: Vec<Option<u64>> = parties(&f.chemin).iter().skip(1).filter_map(|p| suites.iter().find(|(c, _)| c == p).map(|(_, t)| *t)).collect();
        f.parties = total;
        f.taille = if autres.len() as u32 == total - 1 { autres.into_iter().try_fold(f.taille.unwrap_or(0), |s, t| t.map(|t| s + t)) } else { None };
    }
    fichiers.sort_by(|a, b| a.projecteur.cmp(&b.projecteur).then(a.chemin.cmp(&b.chemin)));
    fichiers
}

pub fn url_fichier(depot: &str, chemin: &str) -> String {
    let chemin: String = chemin.split('/').map(|p| p.bytes().map(|o| if o.is_ascii_alphanumeric() || b"-_.".contains(&o) { (o as char).to_string() } else { format!("%{o:02X}") }).collect::<String>()).collect::<Vec<_>>().join("/");
    format!("{HF}/{depot}/resolve/main/{chemin}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noms_de_fichiers() {
        assert!(fichier_valide(Genre::Texte, "org__depot--modele-Q4_K_M.gguf").is_ok());
        assert!(fichier_valide(Genre::Texte, "modele.safetensors").is_err());
        assert!(fichier_valide(Genre::Images, "sdxl.safetensors").is_ok());
        assert!(fichier_valide(Genre::Loras, "o__d--style.safetensors").is_ok());
        assert!(fichier_valide(Genre::Videos, "QuantStack__Wan2.2-TI2V-5B-GGUF--Wan2.2-TI2V-5B-Q8_0.gguf").is_ok());
        assert!(fichier_valide(Genre::Videos, "wan.ckpt").is_err());
        assert!(fichier_valide(Genre::Loras, "style.gguf").is_err());
        assert!(fichier_valide(Genre::Loras, "a>b.safetensors").is_err());
        assert!(fichier_valide(Genre::Texte, "../x.gguf").is_err());
        assert!(fichier_valide(Genre::Texte, "c:x.gguf").is_err());
        assert_eq!(nom_local("org/depot", "sous/modele.gguf"), "org__depot--modele.gguf");
    }

    #[test]
    fn depots_hugging_face() {
        assert!(depot_valide("ggml-org/gemma-3-4b-it-GGUF").is_ok());
        assert!(depot_valide("../x").is_err());
        assert!(depot_valide("a/b/c").is_err());
        assert!(depot_valide("seul").is_err());
        assert_eq!(urls_recherche(Genre::Texte, "qwen 3"), ["https://huggingface.co/api/models?search=qwen%203&filter=gguf&sort=downloads&limit=30"]);
        assert_eq!(urls_recherche(Genre::Images, "edit").len(), 2);
        let d = |id: &str, n| Depot { id: id.into(), telechargements: n, aimes: 0 };
        assert_eq!(fusionner_depots(vec![vec![d("a", 5), d("b", 9)], vec![d("b", 9), d("c", 7)]]), vec![d("b", 9), d("c", 7), d("a", 5)]);
        assert_eq!(url_fichier("o/d", "dir/f 1.gguf"), "https://huggingface.co/o/d/resolve/main/dir/f%201.gguf");
        let json = serde_json::json!([{ "id": "o/d", "downloads": 12, "likes": 3 }, { "pas_d_id": true }]);
        assert_eq!(lire_depots(&json), vec![Depot { id: "o/d".into(), telechargements: 12, aimes: 3 }]);
        let json = serde_json::json!({ "siblings": [{ "rfilename": "README.md" }, { "rfilename": "mmproj-F16.gguf", "size": 5 }, { "rfilename": "m-Q4.gguf", "size": 9 }] });
        let f = lire_fichiers(Genre::Texte, &json);
        assert_eq!(f.iter().map(|f| (f.chemin.as_str(), f.projecteur)).collect::<Vec<_>>(), vec![("m-Q4.gguf", false), ("mmproj-F16.gguf", true)]);
        let json = serde_json::json!({ "siblings": [{ "rfilename": "Q4/m-Q4-00002-of-00002.gguf", "size": 7 }, { "rfilename": "Q4/m-Q4-00001-of-00002.gguf", "size": 5 }, { "rfilename": "Q8/m-Q8-00001-of-00003.gguf", "size": 1 }] });
        let f = lire_fichiers(Genre::Texte, &json);
        assert_eq!(f.iter().map(|f| (f.chemin.as_str(), f.parties, f.taille)).collect::<Vec<_>>(), vec![("Q4/m-Q4-00001-of-00002.gguf", 2, Some(12)), ("Q8/m-Q8-00001-of-00003.gguf", 3, None)]);
    }

    #[test]
    fn modeles_en_plusieurs_parties() {
        assert_eq!(partie("o__d--m-UD-Q4_K_XL-00002-of-00002.gguf"), Some(("o__d--m-UD-Q4_K_XL", 2, 2)));
        assert_eq!(partie("m-Q4_K_M.gguf"), None);
        assert_eq!(partie("m-00003-of-00002.gguf"), None);
        assert_eq!(partie("m-1-of-2.gguf"), None);
        assert_eq!(parties("a-00001-of-00003.gguf"), ["a-00001-of-00003.gguf", "a-00002-of-00003.gguf", "a-00003-of-00003.gguf"]);
        assert_eq!(parties("a-00002-of-00003.gguf"), ["a-00002-of-00003.gguf"]);
        assert_eq!(parties("seul.gguf"), ["seul.gguf"]);
        let racine = std::env::temp_dir().join(format!("estompe-ia-parties-{}", std::process::id()));
        let _ = fs::remove_dir_all(&racine);
        fs::create_dir_all(dossier(&racine, Genre::Texte)).unwrap();
        fs::write(dossier(&racine, Genre::Texte).join("o__d--m-00001-of-00003.gguf"), b"abc").unwrap();
        fs::write(dossier(&racine, Genre::Texte).join("o__d--m-00002-of-00003.gguf"), b"de").unwrap();
        let liste = lister(&racine);
        assert_eq!(liste.iter().map(|m| (m.fichier.as_str(), m.taille, m.manquantes)).collect::<Vec<_>>(), vec![("o__d--m-00001-of-00003.gguf", 5, 1)]);
        fs::remove_dir_all(&racine).unwrap();
    }

    #[test]
    fn import_et_projecteur_associe() {
        let racine = std::env::temp_dir().join(format!("estompe-ia-modeles-{}", std::process::id()));
        let _ = fs::remove_dir_all(&racine);
        let source = std::env::temp_dir().join(format!("estompe-source-{}.gguf", std::process::id()));
        fs::write(&source, b"gguf").unwrap();
        let nom = importer(&racine, Genre::Texte, &source).unwrap();
        assert!(importer(&racine, Genre::Texte, &source).is_err());
        assert!(importer(&racine, Genre::Images, Path::new("/nulle/part.txt")).is_err());
        fs::write(dossier(&racine, Genre::Texte).join("o__d--m.gguf"), b"m").unwrap();
        fs::write(dossier(&racine, Genre::Texte).join("o__d--mmproj-f16.gguf"), b"p").unwrap();
        let liste = lister(&racine);
        assert_eq!(liste.len(), 3);
        assert!(liste.iter().any(|m| m.fichier == nom && m.taille == 4 && !m.projecteur));
        assert_eq!(projecteur_associe(&racine, "o__d--m.gguf").as_deref(), Some("o__d--mmproj-f16.gguf"));
        assert_eq!(projecteur_associe(&racine, &nom), None);
        fs::remove_dir_all(&racine).unwrap();
        fs::remove_file(&source).unwrap();
    }
}
