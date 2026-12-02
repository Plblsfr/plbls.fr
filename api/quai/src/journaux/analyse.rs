use serde::Serialize;
use serde_json::{Map, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Niveau {
    #[serde(rename = "trace")]
    Trace = 1,
    #[serde(rename = "debug")]
    Debug = 2,
    #[serde(rename = "info")]
    Info = 3,
    #[serde(rename = "warn")]
    Warn = 4,
    #[serde(rename = "error")]
    Error = 5,
}

impl Niveau {
    pub fn rang(self) -> i64 {
        self as i64
    }

    pub fn de_rang(r: i64) -> Option<Self> {
        [
            Niveau::Trace,
            Niveau::Debug,
            Niveau::Info,
            Niveau::Warn,
            Niveau::Error,
        ]
        .into_iter()
        .find(|n| n.rang() == r)
    }

    pub fn lire(mot: &str) -> Option<Self> {
        match mot.to_ascii_uppercase().as_str() {
            "TRACE" => Some(Niveau::Trace),
            "DEBUG" => Some(Niveau::Debug),
            "INFO" | "NOTICE" => Some(Niveau::Info),
            "WARN" | "WARNING" => Some(Niveau::Warn),
            "ERROR" | "ERR" | "FATAL" | "CRITICAL" | "CRIT" | "PANIC" | "EMERG" | "ALERT" => {
                Some(Niveau::Error)
            }
            _ => None,
        }
    }
}

pub fn sans_ansi(texte: &str) -> String {
    if !texte.contains('\u{1b}') {
        return texte.to_string();
    }
    let mut sortie = String::with_capacity(texte.len());
    let mut c = texte.chars().peekable();
    while let Some(x) = c.next() {
        if x != '\u{1b}' {
            sortie.push(x);
            continue;
        }
        match c.next() {
            Some('[') => {
                for y in c.by_ref() {
                    if ('\u{40}'..='\u{7e}').contains(&y) {
                        break;
                    }
                }
            }
            Some(']') => {
                while let Some(y) = c.next() {
                    if y == '\u{7}' {
                        break;
                    }
                    if y == '\u{1b}' {
                        c.next_if_eq(&'\\');
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    sortie
}

fn horodatage(mot: &str) -> bool {
    mot.starts_with(|c: char| c.is_ascii_digit())
        && mot.contains([':', '-'])
        && mot
            .chars()
            .all(|c| c.is_ascii_digit() || ":-.,TZ+".contains(c))
}

fn niveau_texte(texte: &str) -> Option<Niveau> {
    let mut mots = texte.split_whitespace();
    let mut ignores = 0;
    for m in mots.by_ref() {
        if ignores < 2 && horodatage(m) {
            ignores += 1;
            continue;
        }
        if let Some(n) = Niveau::lire(m.trim_matches(['[', ']', ':', '<', '>'])) {
            return Some(n);
        }
        break;
    }
    texte.split_whitespace().find_map(|m| {
        m.strip_prefix("level=")
            .or_else(|| m.strip_prefix("lvl="))
            .and_then(|v| Niveau::lire(v.trim_matches('"')))
    })
}

fn objet(texte: &str) -> Option<Map<String, Value>> {
    let t = texte.trim();
    if !t.starts_with('{') {
        return None;
    }
    match serde_json::from_str(t) {
        Ok(Value::Object(o)) => Some(o),
        _ => None,
    }
}

fn niveau_json(o: &Map<String, Value>) -> Option<Niveau> {
    ["level", "severity", "lvl"]
        .iter()
        .find_map(|k| o.get(*k)?.as_str())
        .and_then(Niveau::lire)
}

pub fn niveau(texte: &str) -> Option<Niveau> {
    match objet(texte) {
        Some(o) => niveau_json(&o),
        None => niveau_texte(texte),
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Analyse {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<Niveau>,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fields: Option<Map<String, Value>>,
}

const CLES_ENVELOPPE: [&str; 7] = [
    "timestamp",
    "time",
    "ts",
    "level",
    "severity",
    "lvl",
    "fields",
];

pub fn analyser(texte: &str) -> Analyse {
    let Some(o) = objet(texte) else {
        return Analyse {
            level: niveau_texte(texte),
            message: texte.to_string(),
            fields: None,
        };
    };
    let level = niveau_json(&o);
    let mut champs = match o.get("fields") {
        Some(Value::Object(f)) => f.clone(),
        _ => Map::new(),
    };
    let message = champs
        .remove("message")
        .or_else(|| o.get("message").cloned())
        .or_else(|| o.get("msg").cloned())
        .map(|m| match m {
            Value::String(s) => s,
            v => v.to_string(),
        });
    for (k, v) in &o {
        if !CLES_ENVELOPPE.contains(&k.as_str()) && k != "message" && k != "msg" {
            champs.insert(k.clone(), v.clone());
        }
    }
    Analyse {
        level,
        message: message.unwrap_or_else(|| texte.to_string()),
        fields: (!champs.is_empty()).then_some(champs),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn json_tracing_lu() {
        let l = r#"{"timestamp":"2026-12-02T06:29:06.123456Z","level":"WARN","fields":{"message":"lent","duree_ms":812},"target":"sillon::taches"}"#;
        let a = analyser(l);
        assert_eq!(a.level, Some(Niveau::Warn));
        assert_eq!(a.message, "lent");
        assert_eq!(
            Value::Object(a.fields.unwrap()),
            json!({"duree_ms": 812, "target": "sillon::taches"})
        );
        let a = analyser(r#"{"level":"error","msg":"boum"}"#);
        assert_eq!((a.level, a.message.as_str()), (Some(Niveau::Error), "boum"));
        assert!(a.fields.is_none());
        let a = analyser("{pas du json");
        assert_eq!((a.level, a.message.as_str()), (None, "{pas du json"));
    }

    #[test]
    fn niveau_texte_du_format_par_defaut_de_tracing() {
        let brut = "\u{1b}[2m2026-12-02T06:29:06.123456Z\u{1b}[0m \u{1b}[32m INFO\u{1b}[0m \u{1b}[2maegis\u{1b}[0m\u{1b}[2m:\u{1b}[0m aegis à l'écoute";
        let l = sans_ansi(brut);
        assert_eq!(
            l,
            "2026-12-02T06:29:06.123456Z  INFO aegis: aegis à l'écoute"
        );
        assert_eq!(niveau(&l), Some(Niveau::Info));
        assert_eq!(niveau("WARN lent"), Some(Niveau::Warn));
        assert_eq!(niveau("[ERROR] boum"), Some(Niveau::Error));
        assert_eq!(
            niveau("2026-12-02 06:29:06,123 DEBUG x"),
            Some(Niveau::Debug)
        );
        assert_eq!(niveau("t=1 level=warn msg=x"), Some(Niveau::Warn));
        assert_eq!(niveau("GET /healthz 200"), None);
        assert_eq!(niveau("information sans niveau"), None);
        assert_eq!(sans_ansi("a\u{1b}]0;titre\u{7}b"), "ab");
    }
}
