pub struct Regle {
    pub cle: &'static str,
    pub alerte: bool,
    pub ponctuelle: bool,
    pub sql: &'static str,
}

const fn regle(cle: &'static str, alerte: bool, ponctuelle: bool, sql: &'static str) -> Regle {
    Regle {
        cle,
        alerte,
        ponctuelle,
        sql,
    }
}

pub const REGLES: [Regle; 13] = [
    regle(
        "crash",
        true,
        true,
        "SELECT source, '', min(le), max(le), count(*) FROM lignes
         WHERE le > now() - interval '10 minutes' AND niveau = 'ERROR' AND cible = 'panique' GROUP BY source",
    ),
    regle(
        "errors",
        true,
        false,
        "SELECT source, '', min(le), max(le), count(*) FROM lignes
         WHERE le > now() - interval '5 minutes' AND niveau = 'ERROR' AND cible = 'requete' GROUP BY source HAVING count(*) >= 10",
    ),
    regle(
        "refused",
        true,
        false,
        "SELECT ip, '', min(le), max(le), count(*) FROM lignes
         WHERE le > now() - interval '10 minutes' AND niveau = 'WARN' AND cible = 'requete' AND statut IN (401, 403, 429) AND ip IS NOT NULL
         GROUP BY ip HAVING count(*) >= 30",
    ),
    regle(
        "scan",
        false,
        false,
        "SELECT ip, '', min(le), max(le), count(DISTINCT chemin) FROM lignes
         WHERE le > now() - interval '10 minutes' AND cible = 'requete' AND statut = 404 AND route IS NULL AND ip IS NOT NULL
         GROUP BY ip HAVING count(DISTINCT chemin) >= 20",
    ),
    regle(
        "password",
        true,
        false,
        "SELECT compte, '', min(le), max(le), count(*) FROM lignes
         WHERE le > now() - interval '10 minutes' AND cible = 'connexion' AND details->>'genre' = 'LOGIN_ERROR' AND compte IS NOT NULL
         GROUP BY compte HAVING count(*) >= 10",
    ),
    regle(
        "password_ip",
        true,
        false,
        "SELECT ip, '', min(le), max(le), count(*) FROM lignes
         WHERE le > now() - interval '10 minutes' AND cible = 'connexion' AND details->>'genre' = 'LOGIN_ERROR' AND ip IS NOT NULL
         GROUP BY ip HAVING count(*) >= 15",
    ),
    regle(
        "new_ip",
        true,
        true,
        "SELECT compte, ip, min(le), max(le), count(*) FROM lignes c
         WHERE le > now() - interval '1 hour' AND cible = 'connexion' AND details->>'genre' = 'LOGIN' AND ip IS NOT NULL
           AND compte IN (SELECT a.compte FROM lignes a WHERE a.cible IN ('action', 'consultation') AND a.compte NOT LIKE 'service:%')
           AND EXISTS (SELECT FROM lignes p WHERE p.cible = 'connexion' AND p.details->>'genre' = 'LOGIN' AND p.compte = c.compte AND p.le < c.le)
           AND NOT EXISTS (SELECT FROM lignes p WHERE p.cible = 'connexion' AND p.details->>'genre' = 'LOGIN' AND p.compte = c.compte AND p.ip = c.ip AND p.le < c.le)
         GROUP BY compte, ip",
    ),
    regle(
        "credential",
        true,
        true,
        "SELECT compte, '', min(le), max(le), count(*) FROM lignes
         WHERE le > now() - interval '1 hour'
           AND (cible = 'connexion' AND details->>'genre' ~ '^(UPDATE|REMOVE|RESET)_'
             OR source = 'security' AND cible = 'requete' AND route ~ '^/auth/account/(password|recovery-codes|(email|otp|passkey)/(confirm|remove))$' AND statut < 300)
           AND compte IN (SELECT a.compte FROM lignes a WHERE a.cible IN ('action', 'consultation') AND a.compte NOT LIKE 'service:%')
         GROUP BY compte",
    ),
    regle(
        "volume",
        true,
        false,
        "SELECT compte, '', min(le), max(le), count(*) FROM lignes l
         WHERE le > now() - interval '1 hour' AND cible = 'requete' AND compte NOT LIKE 'service:%' GROUP BY compte
         HAVING count(*) >= 5000 AND count(*) >= 5 * COALESCE((SELECT max(n) FROM (
           SELECT count(*) AS n FROM lignes p WHERE p.compte = l.compte AND p.cible = 'requete'
             AND p.le BETWEEN now() - interval '7 days' AND now() - interval '1 hour' GROUP BY date_trunc('hour', p.le)) h), 0)",
    ),
    regle(
        "silence",
        true,
        false,
        "SELECT source, '', vu, now(), (extract(epoch FROM now() - vu) / 60)::bigint FROM services
         WHERE vu < now() - interval '10 minutes' AND vu > now() - interval '7 days'",
    ),
    regle(
        "vps",
        true,
        true,
        "SELECT message, COALESCE(details->>'objet', ''), min(le), max(le), count(*) FROM lignes
         WHERE le > now() - interval '10 minutes' AND cible = 'vps' AND niveau = 'WARN' GROUP BY 1, 2",
    ),
    regle(
        "ssh",
        true,
        true,
        "SELECT ip, COALESCE(details->>'objet', ''), min(le), max(le), count(*) FROM lignes c
         WHERE le > now() - interval '1 hour' AND cible = 'vps' AND details->>'genre' = 'ssh' AND ip IS NOT NULL
           AND NOT EXISTS (SELECT FROM lignes p WHERE p.cible = 'vps' AND p.details->>'genre' = 'ssh' AND p.ip = c.ip AND p.le < c.le)
         GROUP BY 1, 2",
    ),
    regle(
        "flaw",
        true,
        true,
        "SELECT element, '', min(premiere), max(premiere), count(*) FROM failles
         WHERE gravite = 'CRITICAL' AND corrigee <> '' AND premiere > now() - interval '1 day' GROUP BY element",
    ),
];

pub fn regle_de(cle: &str) -> Option<&'static Regle> {
    REGLES.iter().find(|r| r.cle == cle)
}

fn compte(n: i64, un: &str, plusieurs: &str) -> String {
    format!("{n} {}", if n > 1 { plusieurs } else { un })
}

pub fn nom_service(source: &str) -> String {
    match source {
        "regie" => "Régie".into(),
        "vps" => "Le VPS".into(),
        _ => {
            let mut c = source.chars();
            c.next()
                .map(|p| p.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        }
    }
}

pub fn phrase(cle: &str, sujet: &str, precision: &str, n: i64) -> (String, String) {
    let service = nom_service(sujet);
    match cle {
        "crash" => (
            format!("{service} a planté"),
            format!("{} en 10 minutes", compte(n, "plantage", "plantages")),
        ),
        "errors" => (
            format!("{service} répond par des erreurs"),
            format!("Jusqu’à {n} erreurs en 5 minutes"),
        ),
        "refused" => (
            format!("{sujet} insiste malgré les refus"),
            format!("Jusqu’à {n} refus en 10 minutes"),
        ),
        "scan" => (
            format!("{sujet} cherche des pages au hasard"),
            format!("Jusqu’à {n} pages inconnues en 10 minutes"),
        ),
        "password" => (
            format!("Quelqu’un essaie d’entrer dans le compte {sujet}"),
            format!("Jusqu’à {n} connexions ratées en 10 minutes"),
        ),
        "password_ip" => (
            format!("{sujet} essaie des mots de passe"),
            format!("Jusqu’à {n} connexions ratées en 10 minutes"),
        ),
        "new_ip" => (
            format!("Connexion de {sujet}, administrateur, depuis une nouvelle adresse"),
            format!("Adresse {precision}, jamais vue en 30 jours"),
        ),
        "credential" => (
            format!("Moyen de connexion changé pour {sujet}, administrateur"),
            "Mot de passe, e-mail, double authentification ou clé d’accès".into(),
        ),
        "volume" => (
            format!("{sujet} fait beaucoup plus de requêtes que d’habitude"),
            format!("Jusqu’à {n} requêtes en une heure"),
        ),
        "silence" => (
            format!("{service} n’envoie plus rien"),
            format!("Silence de {}", compte(n, "minute", "minutes")),
        ),
        "vps" => (format!("Sur le VPS, {sujet}"), precision.to_string()),
        "ssh" => (
            format!("Connexion SSH au VPS depuis {sujet}"),
            format!("Compte {precision}, adresse jamais vue en 30 jours"),
        ),
        "flaw" => (
            format!(
                "{sujet} : {}",
                compte(n, "nouvelle faille critique", "nouvelles failles critiques")
            ),
            "Une correction existe".into(),
        ),
        _ => (format!("{cle} : {sujet}"), precision.to_string()),
    }
}

pub fn sujet_est_un_compte(cle: &str) -> bool {
    matches!(cle, "password" | "new_ip" | "credential" | "volume")
}
