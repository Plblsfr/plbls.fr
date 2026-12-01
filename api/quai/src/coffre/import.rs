use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    modele::{COMMUN, Etat, Valeur, cle_valide},
    operations::Operation,
};

pub const SUFFIXES_SECRETS: [&str; 5] = ["_KEY", "_SECRET", "_TOKEN", "_PASSWORD", "_PASS"];

#[derive(Debug)]
pub struct LigneEnv {
    pub ligne: usize,
    pub cle: String,
    pub valeur: Valeur,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Remarque {
    pub line: usize,
    pub message: String,
}

#[derive(Debug, Default)]
pub struct Analyse {
    pub lignes: Vec<LigneEnv>,
    pub erreurs: Vec<Remarque>,
    pub avertissements: Vec<Remarque>,
    pub ignorees: usize,
}

fn fermeture(corps: &str, q: char) -> Option<usize> {
    let mut echappe = false;
    for (i, c) in corps.char_indices() {
        if q == '"' && echappe {
            echappe = false;
        } else if q == '"' && c == '\\' {
            echappe = true;
        } else if c == q {
            return Some(i);
        }
    }
    None
}

fn desechapper(v: &str) -> String {
    let mut sortie = String::with_capacity(v.len());
    let mut c = v.chars();
    while let Some(x) = c.next() {
        if x != '\\' {
            sortie.push(x);
            continue;
        }
        match c.next() {
            Some('n') => sortie.push('\n'),
            Some('r') => sortie.push('\r'),
            Some('t') => sortie.push('\t'),
            Some(y @ ('"' | '\\' | '$' | '\'')) => sortie.push(y),
            Some(y) => {
                sortie.push('\\');
                sortie.push(y);
            }
            None => sortie.push('\\'),
        }
    }
    sortie
}

fn sans_commentaire(v: &str) -> &str {
    let mut prec = ' ';
    for (i, c) in v.char_indices() {
        if c == '#' && prec.is_whitespace() && i > 0 {
            return v[..i].trim_end();
        }
        prec = c;
    }
    v.trim_end()
}

pub fn analyser(texte: &str) -> Analyse {
    let lignes: Vec<&str> = texte
        .split('\n')
        .map(|l| l.trim_end_matches('\r'))
        .collect();
    let mut a = Analyse::default();
    let mut vues: BTreeMap<String, usize> = BTreeMap::new();
    let mut i = 0;
    while i < lignes.len() {
        let numero = i + 1;
        let l = lignes[i].trim_start();
        i += 1;
        if l.trim().is_empty() || l.starts_with('#') {
            if i < lignes.len() || !l.is_empty() {
                a.ignorees += 1;
            }
            continue;
        }
        let erreur = |a: &mut Analyse, message: &str| {
            a.erreurs.push(Remarque {
                line: numero,
                message: message.into(),
            })
        };
        let l = l.strip_prefix("export ").map_or(l, str::trim_start);
        let Some((cle, reste)) = l.split_once('=') else {
            erreur(&mut a, "« CLÉ=valeur » attendu");
            continue;
        };
        let cle = cle.trim();
        if !cle_valide(cle) {
            erreur(
                &mut a,
                "nom de variable invalide (lettres, chiffres et « _ », sans chiffre en tête)",
            );
            continue;
        }
        let reste = reste.trim_start();
        let valeur = match reste.chars().next() {
            Some(q @ ('"' | '\'')) => {
                let mut contenu = String::new();
                let mut corps = &reste[1..];
                let mut ferme = None;
                loop {
                    if let Some(f) = fermeture(corps, q) {
                        contenu.push_str(&corps[..f]);
                        ferme = Some(corps[f + 1..].trim());
                        break;
                    }
                    contenu.push_str(corps);
                    if i >= lignes.len() {
                        break;
                    }
                    contenu.push('\n');
                    corps = lignes[i];
                    i += 1;
                }
                match ferme {
                    None => {
                        erreur(&mut a, "guillemet non fermé");
                        continue;
                    }
                    Some(apres) if !apres.is_empty() && !apres.starts_with('#') => {
                        erreur(&mut a, "texte après le guillemet fermant");
                        continue;
                    }
                    Some(_) if q == '"' => desechapper(&contenu),
                    Some(_) => contenu,
                }
            }
            _ => sans_commentaire(reste).to_string(),
        };
        let valeur = Valeur::from(valeur);
        if let Err(e) = valeur.verifier() {
            erreur(&mut a, &e);
            continue;
        }
        if let Some(avant) = vues.insert(cle.to_string(), a.lignes.len()) {
            let precedente = a.lignes[avant].ligne;
            a.avertissements.push(Remarque {
                line: numero,
                message: format!(
                    "{cle} déjà donnée ligne {precedente} : la dernière valeur est gardée"
                ),
            });
            a.lignes[avant].valeur = valeur;
            a.lignes[avant].ligne = numero;
            continue;
        }
        a.lignes.push(LigneEnv {
            ligne: numero,
            cle: cle.to_string(),
            valeur,
        });
    }
    a
}

pub fn suffixe_secret(cle: &str) -> Option<&'static str> {
    SUFFIXES_SECRETS
        .into_iter()
        .find(|s| cle.ends_with(s) || cle == &s[1..])
}

fn reference(v: &str) -> Option<String> {
    let debut = v.find("${{")?;
    let reste = &v[debut + 3..];
    Some(
        reste
            .find("}}")
            .map_or(reste, |f| &reste[..f])
            .trim()
            .to_string(),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Skip,
    Import,
    Inherit,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Apercu {
    pub line: usize,
    pub key: String,
    pub status: &'static str,
    pub secret: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secret_detected: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous_value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_decision: Option<Decision>,
    pub inherited: bool,
    pub overrides_common: bool,
}

pub fn apercu(etat: &Etat, portee: &str, a: &Analyse, detecter: bool) -> Vec<Apercu> {
    a.lignes
        .iter()
        .map(|l| {
            let k = l.cle.as_str();
            let detecte = suffixe_secret(k).filter(|_| detecter);
            let propre = etat.entree(portee, k);
            let commune = (portee != COMMUN).then(|| etat.entree(COMMUN, k)).flatten();
            let herite = portee != COMMUN && etat.herite(portee, k);
            let mut r = Apercu {
                line: l.ligne,
                key: k.to_string(),
                status: "new",
                secret: propre.or(commune).map_or(detecte.is_some(), |e| e.secret),
                secret_detected: None,
                value: None,
                previous_value: None,
                reason: None,
                reference: None,
                default_decision: None,
                inherited: herite && propre.is_none(),
                overrides_common: false,
            };
            if let Some(re) = reference(l.valeur.texte()) {
                r.status = "to_decide";
                r.reason = Some("reference");
                r.reference = Some(re);
                r.default_decision = Some(Decision::Skip);
                return r;
            }
            match (propre, commune) {
                (Some(e), _) => {
                    if e.valeur == l.valeur {
                        r.status = "same";
                    } else {
                        r.status = "changed";
                        if !e.secret {
                            r.previous_value = Some(e.valeur.texte().to_string());
                        }
                    }
                }
                (None, Some(c)) if c.valeur == l.valeur => {
                    if herite {
                        r.status = "same";
                    } else {
                        r.status = "to_decide";
                        r.reason = Some("common_duplicate");
                        r.default_decision = Some(Decision::Inherit);
                    }
                }
                (None, Some(_)) => {
                    r.secret = detecte.is_some();
                    r.secret_detected = detecte;
                    r.overrides_common = herite;
                    r.inherited = false;
                }
                (None, None) => r.secret_detected = detecte,
            }
            if !r.secret {
                r.value = Some(l.valeur.texte().to_string());
            }
            r
        })
        .collect()
}

pub fn operations(
    etat: &Etat,
    portee: &str,
    a: &Analyse,
    detecter: bool,
    decisions: &BTreeMap<String, Decision>,
) -> Result<Vec<Operation>, String> {
    if let Some(e) = a.erreurs.first() {
        return Err(format!("ligne {} : {}", e.line, e.message));
    }
    if let Some(k) = decisions
        .keys()
        .find(|k| !a.lignes.iter().any(|l| &l.cle == *k))
    {
        return Err(format!("decisions : {k} n'est pas dans le texte collé"));
    }
    let mut ops = vec![];
    for (l, ap) in a.lignes.iter().zip(apercu(etat, portee, a, detecter)) {
        let choix = decisions.get(&ap.key).copied().or(ap.default_decision);
        let poser = |secret: Option<bool>| Operation::Set {
            scope: portee.to_string(),
            key: ap.key.clone(),
            value: Some(l.valeur.clone()),
            secret,
            description: None,
            injection: None,
        };
        let op = match (ap.status, ap.reason, choix) {
            (_, _, Some(Decision::Skip)) | ("same", _, _) => None,
            ("new" | "changed", _, Some(Decision::Inherit))
            | (_, Some("reference"), Some(Decision::Inherit)) => {
                return Err(format!(
                    "{} : seule une valeur identique aux communs s'hérite",
                    ap.key
                ));
            }
            (_, Some("reference"), _) => {
                return Err(format!(
                    "{} : une référence ne s'importe pas, saisir la valeur dans le brouillon",
                    ap.key
                ));
            }
            (_, Some("common_duplicate"), Some(Decision::Inherit)) => Some(Operation::Inherit {
                scope: portee.to_string(),
                key: ap.key.clone(),
            }),
            ("new", _, _) | (_, Some("common_duplicate"), _) => Some(poser(Some(ap.secret))),
            _ => Some(poser(None)),
        };
        ops.extend(op);
    }
    Ok(ops)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coffre::modele::entree_test;

    fn paires(a: &Analyse) -> Vec<(usize, &str, &str)> {
        a.lignes
            .iter()
            .map(|l| (l.ligne, l.cle.as_str(), l.valeur.texte()))
            .collect()
    }

    #[test]
    fn analyse_du_texte() {
        let a = analyser(
            "# commentaire ignoré\r\n\nRUST_LOG=info,estompe=debug\nexport ESTOMPE_MAX_UPLOAD_MB = 200 # en Mo\n\
             GIPHY_API_KEY=\"Kd82 #pas un commentaire\"\nSIMPLE='a\\nb $X'\nDOUBLE=\"a\\nb \\\"c\\\" \\\\ \\$X\"\n\
             VIDE=\nHASH=a#b\nPEM=\"-----BEGIN\nMIIE\n-----END\"\nURL=postgres://u:p@h:5432/db?x=1\n\
             RUST_LOG=warn\n  INDENTE=1\n",
        );
        assert!(a.erreurs.is_empty(), "{:?}", a.erreurs);
        assert_eq!(
            paires(&a),
            vec![
                (14, "RUST_LOG", "warn"),
                (4, "ESTOMPE_MAX_UPLOAD_MB", "200"),
                (5, "GIPHY_API_KEY", "Kd82 #pas un commentaire"),
                (6, "SIMPLE", "a\\nb $X"),
                (7, "DOUBLE", "a\nb \"c\" \\ $X"),
                (8, "VIDE", ""),
                (9, "HASH", "a#b"),
                (10, "PEM", "-----BEGIN\nMIIE\n-----END"),
                (13, "URL", "postgres://u:p@h:5432/db?x=1"),
                (15, "INDENTE", "1"),
            ]
        );
        assert_eq!(a.ignorees, 2);
        assert_eq!(a.avertissements.len(), 1);
        assert!(a.avertissements[0].message.contains("ligne 3"));
    }

    #[test]
    fn erreurs_de_syntaxe() {
        let a = analyser("SANS_EGAL\n1A=x\nA-B=x\nAPRES=\"x\" y\nBON=1\nOUVERT=\"abc\nsuite\n");
        let lignes: Vec<usize> = a.erreurs.iter().map(|e| e.line).collect();
        assert_eq!(lignes, vec![1, 2, 3, 4, 6]);
        assert!(a.erreurs[3].message.contains("après"));
        assert!(a.erreurs[4].message.contains("guillemet"));
        assert_eq!(paires(&a), vec![(5, "BON", "1")]);
    }

    #[test]
    fn detection_des_secrets() {
        for k in [
            "GIPHY_API_KEY",
            "LIVEKIT_API_SECRET",
            "AEGIS_TOKEN",
            "DB_PASSWORD",
            "SMTP_PASS",
            "TOKEN",
        ] {
            assert!(suffixe_secret(k).is_some(), "{k}");
        }
        for k in ["RUST_LOG", "KEYCLOAK_URL", "PASSWORD_MIN", "MONKEY"] {
            assert!(suffixe_secret(k).is_none(), "{k}");
        }
        assert_eq!(suffixe_secret("GIPHY_API_KEY"), Some("_KEY"));
    }

    fn etat() -> Etat {
        let mut e = Etat::default();
        e.services.insert("estompe-api".into());
        let mut poser = |p: &str, k: &str, v: &str, s: bool| {
            e.entrees.insert((p.into(), k.into()), entree_test(v, s));
        };
        poser(
            COMMUN,
            "DATABASE_URL",
            "postgres://postgres-main:5432",
            false,
        );
        poser(COMMUN, "REDIS_PASSWORD", "r3dis", true);
        poser(COMMUN, "PUBLIC_URL", "https://plbls.fr", false);
        poser("estompe-api", "RUST_LOG", "info", false);
        poser("estompe-api", "AEGIS_TOKEN_ESTOMPE", "s3cr3t", true);
        e.heritages
            .insert(("estompe-api".into(), "REDIS_PASSWORD".into()));
        e
    }

    const COLLE: &str = "RUST_LOG=info,estompe=debug\nESTOMPE_MAX_UPLOAD_MB=200\nGIPHY_API_KEY=Kd82hQx0Lm\n\
        LIVEKIT_API_SECRET=${{vault.plbls.estompe:LIVEKIT_API_SECRET}}\nDATABASE_URL=postgres://postgres-main:5432\n\
        # commentaire ignoré\nAEGIS_TOKEN_ESTOMPE=s3cr3t\nREDIS_PASSWORD=r3dis\nPUBLIC_URL=https://estompe.plbls.fr\n";

    #[test]
    fn apercu_d_un_collage() {
        let e = etat();
        let a = analyser(COLLE);
        let ap = apercu(&e, "estompe-api", &a, true);
        let resume: Vec<(&str, &str, bool, Option<&str>)> = ap
            .iter()
            .map(|r| (r.key.as_str(), r.status, r.secret, r.reason))
            .collect();
        assert_eq!(
            resume,
            vec![
                ("RUST_LOG", "changed", false, None),
                ("ESTOMPE_MAX_UPLOAD_MB", "new", false, None),
                ("GIPHY_API_KEY", "new", true, None),
                ("LIVEKIT_API_SECRET", "to_decide", true, Some("reference")),
                ("DATABASE_URL", "to_decide", false, Some("common_duplicate")),
                ("AEGIS_TOKEN_ESTOMPE", "same", true, None),
                ("REDIS_PASSWORD", "same", true, None),
                ("PUBLIC_URL", "new", false, None),
            ]
        );
        assert_eq!(ap[0].previous_value.as_deref(), Some("info"));
        assert_eq!(ap[0].value.as_deref(), Some("info,estompe=debug"));
        assert_eq!(ap[2].secret_detected, Some("_KEY"));
        assert_eq!(
            ap[3].reference.as_deref(),
            Some("vault.plbls.estompe:LIVEKIT_API_SECRET")
        );
        assert!(ap[6].inherited);
        let texte = serde_json::to_string(&ap).unwrap();
        for s in ["Kd82hQx0Lm", "s3cr3t", "r3dis"] {
            assert!(!texte.contains(s), "{s}");
        }
        let sans = apercu(&e, "estompe-api", &a, false);
        assert!(!sans[2].secret);
        assert_eq!(sans[2].value.as_deref(), Some("Kd82hQx0Lm"));
    }

    #[test]
    fn operations_d_un_collage() {
        let e = etat();
        let a = analyser(COLLE);
        let ops = operations(&e, "estompe-api", &a, true, &BTreeMap::new()).unwrap();
        let resume: Vec<String> = ops
            .iter()
            .map(|o| match o {
                Operation::Set { key, secret, .. } => format!("set {key} {secret:?}"),
                Operation::Inherit { key, .. } => format!("inherit {key}"),
                autre => format!("{autre:?}"),
            })
            .collect();
        assert_eq!(
            resume,
            vec![
                "set RUST_LOG None",
                "set ESTOMPE_MAX_UPLOAD_MB Some(false)",
                "set GIPHY_API_KEY Some(true)",
                "inherit DATABASE_URL",
                "set PUBLIC_URL Some(false)",
            ]
        );
        let decisions = BTreeMap::from([
            ("DATABASE_URL".to_string(), Decision::Import),
            ("GIPHY_API_KEY".to_string(), Decision::Skip),
        ]);
        let ops = operations(&e, "estompe-api", &a, true, &decisions).unwrap();
        assert!(
            ops.iter()
                .any(|o| matches!(o, Operation::Set { key, .. } if key == "DATABASE_URL"))
        );
        assert!(!ops.iter().any(|o| o.cle() == "GIPHY_API_KEY"));
        assert!(!ops.iter().any(|o| matches!(o, Operation::Delete { .. })));
        for (k, d) in [
            ("LIVEKIT_API_SECRET", Decision::Import),
            ("RUST_LOG", Decision::Inherit),
            ("ABSENTE", Decision::Skip),
        ] {
            let decisions = BTreeMap::from([(k.to_string(), d)]);
            assert!(
                operations(&e, "estompe-api", &a, true, &decisions).is_err(),
                "{k}"
            );
        }
        assert!(
            operations(
                &e,
                "estompe-api",
                &analyser("A=1\nfaux\n"),
                true,
                &BTreeMap::new()
            )
            .is_err()
        );
    }
}
