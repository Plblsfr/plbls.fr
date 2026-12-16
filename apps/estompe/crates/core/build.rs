use std::path::Path;

fn main() {
    let chemin = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../plbls.env");
    println!("cargo:rerun-if-changed={}", chemin.display());
    let texte = std::fs::read_to_string(&chemin).expect("plbls.env illisible");
    for cle in ["KEYCLOAK_ISSUER", "GATEWAY_URL", "WEB_PUBLIC_URL"] {
        let valeur = texte
            .lines()
            .filter_map(|l| l.trim().strip_prefix(cle)?.strip_prefix('='))
            .last()
            .unwrap_or_else(|| panic!("{cle} absent de plbls.env"));
        println!("cargo:rustc-env=PLBLS_{cle}={valeur}");
    }
}
