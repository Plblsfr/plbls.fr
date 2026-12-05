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

pub fn lire(octets: &[u8]) -> Result<Tableau, String> {
    let octets = octets.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(octets);
    let mut lecteur = ::csv::ReaderBuilder::new()
        .delimiter(separateur(octets))
        .flexible(true)
        .has_headers(true)
        .from_reader(octets);
    let entetes = lecteur
        .headers()
        .map_err(|e| format!("en-tête CSV illisible : {e}"))?
        .iter()
        .map(simplifier_texte)
        .collect();
    let lignes = lecteur.records().filter_map(Result::ok).collect();
    Ok(Tableau { entetes, lignes })
}

impl Tableau {
    pub fn colonne(&self, noms: &[&str]) -> Option<usize> {
        noms.iter().find_map(|n| {
            let n = simplifier_texte(n);
            self.entetes.iter().position(|e| *e == n)
        })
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
