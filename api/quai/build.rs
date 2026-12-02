use std::{
    fs,
    path::{Path, PathBuf},
};

fn lister(racine: &Path, dossier: &Path, sortie: &mut Vec<(String, PathBuf)>) {
    let mut entrees: Vec<_> = fs::read_dir(dossier)
        .unwrap_or_else(|e| panic!("{} : {e}", dossier.display()))
        .filter_map(Result::ok)
        .collect();
    entrees.sort_by_key(|e| e.file_name());
    for e in entrees {
        let chemin = e.path();
        if chemin.is_dir() {
            lister(racine, &chemin, sortie);
        } else if chemin.is_file() {
            let relatif = chemin
                .strip_prefix(racine)
                .expect("fichier sous la racine")
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            sortie.push((relatif, chemin));
        }
    }
}

fn main() {
    let manifeste = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let console = manifeste.join("../../web/quai-console");
    let dist = console.join("dist");
    let remplacement = manifeste.join("src/console/remplacement.html");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", remplacement.display());
    let (origine, fichiers) = if dist.join("index.html").is_file() {
        println!("cargo:rerun-if-changed={}", dist.display());
        let mut f = Vec::new();
        lister(&dist, &dist, &mut f);
        ("construite", f)
    } else {
        if console.is_dir() {
            println!("cargo:rerun-if-changed={}", console.display());
        }
        ("absente", vec![("index.html".to_string(), remplacement)])
    };
    let mut code = format!(
        "pub const ORIGINE: &str = {origine:?};\npub static FICHIERS: &[(&str, &[u8])] = &[\n"
    );
    for (nom, chemin) in &fichiers {
        let absolu = chemin
            .canonicalize()
            .unwrap_or_else(|e| panic!("{} : {e}", chemin.display()));
        code.push_str(&format!(
            "    ({nom:?}, include_bytes!({:?})),\n",
            absolu.to_string_lossy()
        ));
    }
    code.push_str("];\n");
    let sortie = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR")).join("console.rs");
    fs::write(&sortie, code).unwrap_or_else(|e| panic!("{} : {e}", sortie.display()));
}
