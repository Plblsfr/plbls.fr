use std::collections::BTreeSet;

pub const TAG_MAX: usize = 64;
pub const TAGS_MAX: usize = 200;
pub const LIEN_MAX: usize = 300;
pub const LIENS_MAX: usize = 500;

fn hors_code(texte: &str) -> String {
    let mut sortie = String::with_capacity(texte.len());
    let mut cloture: Option<String> = None;
    for ligne in texte.split('\n') {
        let rognee = ligne.trim_start();
        let marque: String = rognee
            .chars()
            .take_while(|c| *c == '`' || *c == '~')
            .collect();
        let est_cloture =
            marque.len() >= 3 && marque.chars().all(|c| c == marque.as_bytes()[0] as char);
        match &cloture {
            Some(m) => {
                if est_cloture
                    && marque.starts_with(m.as_str())
                    && rognee[marque.len()..].trim().is_empty()
                {
                    cloture = None;
                }
                sortie.push('\n');
            }
            None if est_cloture => {
                cloture = Some(marque);
                sortie.push('\n');
            }
            None => {
                sortie.push_str(&sans_code_en_ligne(ligne));
                sortie.push('\n');
            }
        }
    }
    sortie
}

fn sans_code_en_ligne(ligne: &str) -> String {
    let mut sortie = String::with_capacity(ligne.len());
    let car: Vec<char> = ligne.chars().collect();
    let mut i = 0;
    while i < car.len() {
        if car[i] == '`' {
            let debut = i;
            while i < car.len() && car[i] == '`' {
                i += 1;
            }
            let n = i - debut;
            let mut j = i;
            let mut fin = None;
            while j < car.len() {
                if car[j] == '`' {
                    let d = j;
                    while j < car.len() && car[j] == '`' {
                        j += 1;
                    }
                    if j - d == n {
                        fin = Some(j);
                        break;
                    }
                } else {
                    j += 1;
                }
            }
            match fin {
                Some(f) => {
                    sortie.push(' ');
                    i = f;
                }
                None => {
                    for c in &car[debut..i] {
                        sortie.push(*c);
                    }
                }
            }
        } else {
            sortie.push(car[i]);
            i += 1;
        }
    }
    sortie
}

fn car_de_tag(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | '/')
}

pub fn tags(contenu: &str) -> Vec<String> {
    let texte = hors_code(contenu);
    let car: Vec<char> = texte.chars().collect();
    let mut vus = BTreeSet::new();
    for i in 0..car.len() {
        if car[i] != '#' {
            continue;
        }
        let avant = if i == 0 { ' ' } else { car[i - 1] };
        if !(avant.is_whitespace() || matches!(avant, '(' | ',' | ';')) {
            continue;
        }
        let mot: String = car[i + 1..]
            .iter()
            .take_while(|c| car_de_tag(**c))
            .collect();
        let mot = mot.trim_end_matches(['/', '-']).to_lowercase();
        if mot.is_empty() || !mot.chars().any(char::is_alphabetic) || mot.chars().count() > TAG_MAX
        {
            continue;
        }
        vus.insert(mot);
        if vus.len() >= TAGS_MAX {
            break;
        }
    }
    vus.into_iter().collect()
}

pub fn cible(lien: &str) -> Option<String> {
    let t = lien.split(['|', '#']).next().unwrap_or_default().trim();
    (!t.is_empty() && t.chars().count() <= LIEN_MAX).then(|| t.to_lowercase())
}

pub fn liens(contenu: &str) -> Vec<String> {
    let texte = hors_code(contenu);
    let mut vus = BTreeSet::new();
    for ligne in texte.split('\n') {
        let mut reste = ligne;
        while let Some(d) = reste.find("[[") {
            let apres = &reste[d + 2..];
            let Some(f) = apres.find("]]") else { break };
            let interieur = &apres[..f];
            if let Some(k) = interieur.rfind("[[") {
                reste = &apres[k..];
                continue;
            }
            if let Some(c) = cible(interieur) {
                vus.insert(c);
            }
            reste = &apres[f + 2..];
        }
        if vus.len() >= LIENS_MAX {
            break;
        }
    }
    vus.into_iter().collect()
}

pub fn fichiers(contenu: &str) -> Vec<String> {
    let mut vus = BTreeSet::new();
    let mut reste = contenu;
    while let Some(d) = reste.find("griffon:file/") {
        let apres = &reste[d + "griffon:file/".len()..];
        let id: String = apres
            .chars()
            .take_while(|c| c.is_ascii_hexdigit() || *c == '-')
            .collect();
        if uuid::Uuid::parse_str(&id).is_ok() {
            vus.insert(id.to_lowercase());
        }
        reste = apres;
    }
    vus.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_hors_code_et_titres() {
        let md = "# Titre\n\nUne idée #Projet et #projet/griffon, #2024 non.\n\
                  `#pas` ni ```#non```\n```\n#bloc\n```\nmot#colle (#parenthese) #fin-";
        assert_eq!(tags(md), ["fin", "parenthese", "projet", "projet/griffon"]);
    }

    #[test]
    fn tags_bloc_tilde_et_bloc_non_ferme() {
        assert_eq!(tags("~~~\n#a\n~~~\n#b"), ["b"]);
        assert_eq!(tags("#a\n```\n#b"), ["a"]);
        assert_eq!(tags("````\n```\n#a\n````\n#b"), ["b"]);
    }

    #[test]
    fn tags_accentues_et_trop_longs() {
        assert_eq!(tags("#été #Ça"), ["ça", "été"]);
        let long = format!("#{}", "a".repeat(TAG_MAX + 1));
        assert!(tags(&long).is_empty());
    }

    #[test]
    fn liens_avec_alias_ancre_et_embed() {
        let md = "Voir [[Courses]], [[Recette|la recette]], ![[Plan#Étape 2]] et [[ ]].\n\
                  `[[code]]` [[a [[b]]";
        assert_eq!(liens(md), ["b", "courses", "plan", "recette"]);
    }

    #[test]
    fn fichiers_references() {
        let id = "0b8f2a52-6f4e-4a3c-9a1e-2f5c0d7e8a91";
        let md = format!(
            "![x](griffon:file/{id}) ![y](griffon:file/pas-un-id) ![z](griffon:file/{})",
            id.to_uppercase()
        );
        assert_eq!(fichiers(&md), [id]);
    }
}
