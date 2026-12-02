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
}
