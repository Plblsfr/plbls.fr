pub mod depot;
pub mod retention;
pub mod stockage;

pub use depot::{
    Depot, Element, ElementEnvoye, ErreurDepot, Genre, Initialisation, Liberation, Manifeste,
    ManifesteElement, Resume, ResumeElement, Session, Verification, empreinte_cle, generer_cle,
    id_instantane,
};
pub use retention::{Retention, Tri, appliquer};
pub use stockage::{ConfigS3, ErreurStockage, Objet, Stockage, StockageMemoire, StockageS3};

pub(crate) fn hex(octets: &[u8]) -> String {
    octets.iter().map(|o| format!("{o:02x}")).collect()
}

pub(crate) fn depuis_hex(texte: &str) -> Option<Vec<u8>> {
    if !texte.len().is_multiple_of(2) || !texte.bytes().all(|o| o.is_ascii_hexdigit()) {
        return None;
    }
    (0..texte.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(texte.get(i..i + 2)?, 16).ok())
        .collect()
}
