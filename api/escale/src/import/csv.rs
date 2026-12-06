use std::io::{BufRead, Chain, Cursor, Read};

use crate::peage::simplifier_texte;

pub struct Tableau {
    pub entetes: Vec<String>,
    pub lignes: Vec<::csv::StringRecord>,
}

fn separateur(octets: &[u8]) -> u8 {
    let ligne = octets.split(|b| *b == b'\n').next().unwrap_or_default();
    (*b";,\t|")
        .into_iter()
        .max_by_key(|s| ligne.iter().filter(|b| *b == s).count())
        .unwrap_or(b',')
}

pub struct Flux<R: Read> {
    pub entetes: Vec<String>,
    pub lecteur: ::csv::Reader<Chain<Cursor<Vec<u8>>, R>>,
}

pub fn flux<R: BufRead>(mut r: R) -> Result<Flux<R>, String> {
    let mut premiere = Vec::new();
    r.read_until(b'\n', &mut premiere)
        .map_err(|e| format!("lecture CSV : {e}"))?;
    if premiere.starts_with(b"\xEF\xBB\xBF") {
        premiere.drain(..3);
    }
    let mut lecteur = ::csv::ReaderBuilder::new()
        .delimiter(separateur(&premiere))
        .flexible(true)
        .has_headers(true)
        .from_reader(Cursor::new(premiere).chain(r));
    let entetes = lecteur
        .headers()
        .map_err(|e| format!("en-tête CSV illisible : {e}"))?
        .iter()
        .map(simplifier_texte)
        .collect();
    Ok(Flux { entetes, lecteur })
}

pub fn lire(octets: &[u8]) -> Result<Tableau, String> {
    let Flux {
        entetes,
        mut lecteur,
    } = flux(octets)?;
    let lignes = lecteur.records().filter_map(Result::ok).collect();
    Ok(Tableau { entetes, lignes })
}

pub fn position(entetes: &[String], noms: &[&str]) -> Option<usize> {
    noms.iter().find_map(|n| {
        let n = simplifier_texte(n);
        entetes.iter().position(|e| *e == n)
    })
}

impl Tableau {
    pub fn colonne(&self, noms: &[&str]) -> Option<usize> {
        position(&self.entetes, noms)
    }

    pub fn colonne_prefixe(&self, prefixe: &str) -> Option<usize> {
        let p = simplifier_texte(prefixe);
        self.entetes.iter().position(|e| e.starts_with(&p))
    }
}

pub fn champ(ligne: &::csv::StringRecord, i: Option<usize>) -> &str {
    i.and_then(|i| ligne.get(i))
        .map(str::trim)
        .unwrap_or_default()
}

pub fn nombre(s: &str) -> Option<f64> {
    let propre: String = s
        .trim()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '€' && *c != '\u{a0}')
        .map(|c| if c == ',' { '.' } else { c })
        .collect();
    propre.parse::<f64>().ok().filter(|v| v.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separateurs_et_entetes() {
        let t = lire("\u{feff}Nom_du_POI;Latitude;Longitude\nHôtel;47,1;4,8\n".as_bytes()).unwrap();
        assert_eq!(t.entetes, ["nom du poi", "latitude", "longitude"]);
        assert_eq!(t.colonne(&["nom", "Nom_du_POI"]), Some(0));
        assert_eq!(
            nombre(champ(&t.lignes[0], t.colonne(&["latitude"]))),
            Some(47.1)
        );
        let t = lire(b"@lat\t@lon\tname\n47.0\t4.8\tBeaune\n").unwrap();
        assert_eq!(t.colonne(&["lat", "@lat"]), Some(0));
        assert_eq!(champ(&t.lignes[0], t.colonne(&["name"])), "Beaune");
        assert_eq!(champ(&t.lignes[0], None), "");
        assert_eq!(nombre(" 2,90 € "), Some(2.9));
        assert_eq!(nombre("x"), None);
    }
}
