use super::{depot, import::suffixe_secret};
use crate::{etat::AppState, moteur::DetailConteneur};

pub const MASQUE: &str = "***";
const OPTIONS_SECRETES: [&str; 4] = ["--requirepass", "--masterauth", "--password", "--pass"];
const LONGUEUR_MIN: usize = 4;

fn reference(v: &str) -> bool {
    v.strip_prefix("${")
        .and_then(|r| r.strip_suffix('}'))
        .is_some_and(crate::services::cle_variable_valide)
}

fn masque(v: &str) -> String {
    if reference(v) || v.is_empty() {
        v.to_string()
    } else {
        MASQUE.to_string()
    }
}

fn mot(t: &str, suivant: &mut bool) -> String {
    if std::mem::take(suivant) {
        return masque(t);
    }
    if OPTIONS_SECRETES.contains(&t) {
        *suivant = true;
        return t.to_string();
    }
    if let Some(reste) = t.strip_prefix(['>', '<'])
        && !reste.is_empty()
    {
        return format!("{}{}", &t[..1], masque(reste));
    }
    if let Some((nom, valeur)) = t.split_once('=') {
        let secret = OPTIONS_SECRETES.contains(&nom)
            || suffixe_secret(&nom.trim_start_matches('-').to_ascii_uppercase()).is_some();
        if secret {
            return format!("{nom}={}", masque(valeur));
        }
    }
    t.to_string()
}

pub fn masquer_arguments(commande: &mut [String]) {
    let mut suivant = false;
    for a in commande.iter_mut() {
        if a.split_whitespace().nth(1).is_none() {
            *a = mot(a, &mut suivant);
            continue;
        }
        let mut interne = false;
        let mots: Vec<String> = a.split_whitespace().map(|m| mot(m, &mut interne)).collect();
        if mots.iter().zip(a.split_whitespace()).any(|(n, m)| n != m) {
            *a = mots.join(" ");
        }
        suivant = false;
    }
}

pub fn masquer_valeurs(commande: &mut [String], valeurs: &[(&str, &str)]) {
    let mut valeurs: Vec<&(&str, &str)> = valeurs
        .iter()
        .filter(|(_, v)| v.len() >= LONGUEUR_MIN)
        .collect();
    valeurs.sort_by_key(|(_, v)| std::cmp::Reverse(v.len()));
    for a in commande.iter_mut() {
        for (k, v) in &valeurs {
            if a.contains(v) {
                *a = a.replace(v, &format!("${{{k}}}"));
            }
        }
    }
}

#[derive(Default)]
pub struct Masque(Vec<(String, zeroize::Zeroizing<String>)>);

impl Masque {
    pub fn new<'a>(valeurs: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let mut v: Vec<(String, zeroize::Zeroizing<String>)> = vec![];
        for (k, valeur) in valeurs.into_iter().filter(|(_, v)| v.len() >= LONGUEUR_MIN) {
            let json = zeroize::Zeroizing::new(serde_json::to_string(valeur).unwrap_or_default());
            v.push((k.to_string(), zeroize::Zeroizing::new(valeur.to_string())));
            if let Some(e) = json
                .strip_prefix('"')
                .and_then(|j| j.strip_suffix('"'))
                .filter(|e| *e != valeur)
            {
                v.push((k.to_string(), zeroize::Zeroizing::new(e.to_string())));
            }
        }
        v.sort_by_key(|(_, v)| std::cmp::Reverse(v.len()));
        Self(v)
    }

    pub async fn du_coffre(state: &AppState) -> Option<Self> {
        let c = state.coffre()?;
        let etat = depot::charger(state.base(), Some(c))
            .await
            .inspect_err(|e| tracing::warn!("masquage : coffre illisible ({})", e.message))
            .ok()?;
        Some(Self::new(
            etat.entrees
                .iter()
                .filter(|(_, e)| e.secret)
                .map(|((_, k), e)| (k.as_str(), e.valeur.texte())),
        ))
    }

    pub fn appliquer(&self, texte: &str) -> String {
        let mut t = texte.to_string();
        for (k, v) in &self.0 {
            if t.contains(v.as_str()) {
                t = t.replace(v.as_str(), &format!("${{{k}}}"));
            }
        }
        t
    }
}

pub async fn masquer_detail(state: &AppState, d: &mut DetailConteneur) {
    let etat = match state.coffre() {
        Some(c) => depot::charger(state.base(), Some(c)).await.ok(),
        None => None,
    };
    if let Some(etat) = &etat {
        let valeurs: Vec<(&str, &str)> = etat
            .entrees
            .iter()
            .filter(|(_, e)| e.secret)
            .map(|((_, k), e)| (k.as_str(), e.valeur.texte()))
            .collect();
        masquer_valeurs(&mut d.commande, &valeurs);
    }
    if !d.conteneur.gere() {
        masquer_arguments(&mut d.commande);
        for (k, v) in d.env.0.iter_mut() {
            if suffixe_secret(&k.to_ascii_uppercase()).is_some() {
                zeroize::Zeroize::zeroize(v);
                v.push_str(MASQUE);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn masquee(c: &[&str]) -> Vec<String> {
        let mut c: Vec<String> = c.iter().map(|s| s.to_string()).collect();
        masquer_arguments(&mut c);
        c
    }

    #[test]
    fn arguments_secrets_masques() {
        assert_eq!(
            masquee(&[
                "redis-server",
                "--appendonly",
                "yes",
                "--requirepass",
                "s3cr3t-redis",
                "--user",
                "sablier",
                "on",
                ">p4ss-sablier",
                "~sablier:*",
                "-@all",
                "+xadd",
            ]),
            [
                "redis-server",
                "--appendonly",
                "yes",
                "--requirepass",
                "***",
                "--user",
                "sablier",
                "on",
                ">***",
                "~sablier:*",
                "-@all",
                "+xadd",
            ]
        );
        assert_eq!(
            masquee(&[
                "--password=abc",
                "--masterauth",
                "${REDIS_PASSWORD}",
                "DB_PASSWORD=x",
                "MODE=prod"
            ]),
            [
                "--password=***",
                "--masterauth",
                "${REDIS_PASSWORD}",
                "DB_PASSWORD=***",
                "MODE=prod"
            ]
        );
        assert_eq!(
            masquee(&[
                "sh",
                "-c",
                "redis-server --requirepass hop  --port 6379",
                "--port"
            ]),
            [
                "sh",
                "-c",
                "redis-server --requirepass *** --port 6379",
                "--port"
            ]
        );
        assert_eq!(masquee(&["--requirepass"]), ["--requirepass"]);
        assert_eq!(masquee(&["echo", "a > b"]), ["echo", "a > b"]);
    }

    #[test]
    fn valeurs_du_coffre_remplacees() {
        let mut c = vec![
            "--requirepass".to_string(),
            "s3cr3t-redis".to_string(),
            "x=abc".to_string(),
        ];
        masquer_valeurs(
            &mut c,
            &[("REDIS_PASSWORD", "s3cr3t-redis"), ("COURT", "abc")],
        );
        assert_eq!(c, ["--requirepass", "${REDIS_PASSWORD}", "x=abc"]);
    }

    #[test]
    fn masque_de_texte_y_compris_echappe_en_json() {
        let m = Masque::new([
            ("MDP", "a\"b-secret"),
            ("COURT", "abc"),
            ("JETON", "s3cr3t"),
        ]);
        assert_eq!(
            m.appliquer("x a\"b-secret s3cr3t abc"),
            "x ${MDP} ${JETON} abc"
        );
        assert_eq!(
            m.appliquer(r#"{"message":"a\"b-secret"}"#),
            r#"{"message":"${MDP}"}"#
        );
    }
}
