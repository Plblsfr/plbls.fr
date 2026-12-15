use serde::Serialize;

pub const MOTEUR: &str = "https://html.duckduckgo.com/html/";
const RESULTATS_MAX: usize = 8;
const REQUETE_MAX: usize = 400;
pub const PAGES_LUES: usize = 3;
pub const TAILLE_PAGE: usize = 1500;
pub const TAILLE_EXTRAIT: usize = 300;
pub const OCTETS_PAGE_MAX: usize = 2 * 1024 * 1024;
const BLOCS_IGNORES: [&str; 11] = ["script", "style", "noscript", "svg", "head", "nav", "header", "footer", "aside", "form", "template"];

#[derive(Serialize, Debug, PartialEq)]
pub struct Resultat {
    pub titre: String,
    pub url: String,
    pub extrait: String,
    pub contenu: String,
}

pub fn adresse_publique(url: &reqwest::Url) -> bool {
    let Some(hote) = url.host_str() else { return false };
    let hote = hote.trim_start_matches('[').trim_end_matches(']').to_ascii_lowercase();
    if !matches!(url.scheme(), "http" | "https") || hote == "localhost" || hote.ends_with(".localhost") || hote.ends_with(".local") || hote.ends_with(".internal") {
        return false;
    }
    match hote.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(ip)) => !(ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_unspecified() || ip.is_broadcast() || ip.octets()[0] == 100 && ip.octets()[1] & 0xc0 == 64),
        Ok(std::net::IpAddr::V6(ip)) => !(ip.is_loopback() || ip.is_unspecified() || ip.segments()[0] & 0xfe00 == 0xfc00 || ip.segments()[0] & 0xffc0 == 0xfe80 || ip.to_ipv4_mapped().is_some()),
        Err(_) => hote.contains('.'),
    }
}

pub fn tronquer(texte: &str, max: usize) -> String {
    if texte.chars().count() <= max {
        return texte.to_string();
    }
    let coupe: String = texte.chars().take(max).collect();
    let fin = coupe.rfind(' ').filter(|&i| i > max / 2).unwrap_or(coupe.len());
    format!("{}…", coupe[..fin].trim_end())
}

fn sans_blocs(html: &str) -> String {
    let mut texte = html.to_string();
    for balise in BLOCS_IGNORES {
        let (ouvrante, fermante) = (format!("<{balise}"), format!("</{balise}>"));
        let mut depuis = 0;
        while let Some(i) = texte.to_ascii_lowercase()[depuis..].find(&ouvrante).map(|i| i + depuis) {
            let suite = texte.as_bytes().get(i + ouvrante.len()).copied();
            if !matches!(suite, Some(b' ' | b'>' | b'/' | b'\t' | b'\n' | b'\r')) {
                depuis = i + ouvrante.len();
                continue;
            }
            let fin = texte.to_ascii_lowercase()[i..].find(&fermante).map_or(texte.len(), |f| i + f + fermante.len());
            texte.replace_range(i..fin, " ");
            depuis = i;
        }
    }
    texte
}

fn interieur<'a>(html: &'a str, minuscule: &str, balise: &str) -> Option<&'a str> {
    let debut = minuscule.find(&format!("<{balise}"))?;
    let debut = debut + minuscule[debut..].find('>')? + 1;
    let fin = minuscule.rfind(&format!("</{balise}>")).filter(|&f| f > debut)?;
    Some(&html[debut..fin])
}

pub fn texte_page(html: &str, max: usize) -> String {
    let propre = sans_blocs(html);
    let minuscule = propre.to_ascii_lowercase();
    let principal = interieur(&propre, &minuscule, "article").or_else(|| interieur(&propre, &minuscule, "main")).unwrap_or(&propre);
    tronquer(&texte_brut(principal), max)
}

pub fn url_recherche(texte: &str) -> Result<reqwest::Url, String> {
    let texte = texte.trim();
    if texte.is_empty() || texte.chars().count() > REQUETE_MAX {
        return Err("recherche vide ou trop longue".into());
    }
    reqwest::Url::parse_with_params(MOTEUR, [("q", texte)]).map_err(|e| e.to_string())
}

const BALISES_BLOC: [&str; 16] = ["p", "div", "br", "li", "tr", "td", "th", "h1", "h2", "h3", "h4", "h5", "h6", "section", "blockquote", "pre"];

fn texte_brut(html: &str) -> String {
    let mut sortie = String::new();
    let mut reste = html;
    while let Some(i) = reste.find('<') {
        sortie.push_str(&reste[..i]);
        let balise = &reste[i + 1..];
        let nom: String = balise.trim_start_matches('/').chars().take_while(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
        if BALISES_BLOC.contains(&nom.as_str()) {
            sortie.push(' ');
        }
        reste = balise.find('>').map_or("", |f| &balise[f + 1..]);
    }
    sortie.push_str(reste);
    let sortie = sortie.replace("&quot;", "\"").replace("&#x27;", "'").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&nbsp;", " ").replace("&amp;", "&");
    sortie.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn lien_cible(href: &str) -> Option<String> {
    let href = href.replace("&amp;", "&");
    let absolu = if href.starts_with("//") { format!("https:{href}") } else { href };
    let url = reqwest::Url::parse(&absolu).ok()?;
    let cible = match url.query_pairs().find(|(cle, _)| cle == "uddg") {
        Some((_, v)) => reqwest::Url::parse(&v).ok()?,
        None => url,
    };
    let hote = cible.host_str()?;
    (matches!(cible.scheme(), "http" | "https") && !hote.ends_with("duckduckgo.com")).then(|| cible.to_string())
}

fn apres<'a>(texte: &'a str, motif: &str) -> Option<&'a str> {
    texte.find(motif).map(|i| &texte[i + motif.len()..])
}

fn contenu_lien(bloc: &str) -> Option<&str> {
    let debut = apres(bloc, ">")?;
    Some(&debut[..debut.find("</a>")?])
}

pub fn lire_resultats(html: &str) -> Vec<Resultat> {
    let mut sortie = Vec::new();
    for bloc in html.split("class=\"result__a\"").skip(1) {
        let Some(href) = apres(bloc, "href=\"").and_then(|h| h.split('"').next()) else { continue };
        let Some(url) = lien_cible(href) else { continue };
        let titre = contenu_lien(bloc).map(texte_brut).unwrap_or_default();
        let extrait = apres(bloc, "class=\"result__snippet\"").and_then(contenu_lien).map(|t| tronquer(&texte_brut(t), TAILLE_EXTRAIT)).unwrap_or_default();
        if titre.is_empty() || sortie.iter().any(|r: &Resultat| r.url == url) {
            continue;
        }
        sortie.push(Resultat { titre, url, extrait, contenu: String::new() });
        if sortie.len() == RESULTATS_MAX {
            break;
        }
    }
    sortie
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = r#"<div class="result results_links result--ad"><a rel="nofollow" class="result__a" href="https://duckduckgo.com/y.js?ad_domain=pub.example">Pub</a></div>
<div class="result results_links"><h2 class="result__title">
  <a rel="nofollow" class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Ftauri.app%2F&amp;rut=344">Tauri 2.0 | Tauri</a></h2>
  <a class="result__url" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Ftauri.app%2F&amp;rut=344">tauri.app</a>
  <a class="result__snippet" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Ftauri.app%2F&amp;rut=344">Application logic in <b>Rust</b> &amp; JS, l&#x27;app.</a></div>
<div class="result results_links"><a rel="nofollow" class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fen.wikipedia.org%2Fwiki%2FTauri_(software_framework)&amp;rut=a40">Tauri (software framework) - Wikipedia</a>
  <a class="result__snippet" href="x">Open-source framework.</a></div>
<div class="result results_links"><a rel="nofollow" class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Ftauri.app%2F&amp;rut=999">Doublon</a></div>"#;

    #[test]
    fn lit_les_resultats_sans_publicite_ni_doublon() {
        assert_eq!(
            lire_resultats(PAGE),
            vec![
                Resultat { titre: "Tauri 2.0 | Tauri".into(), url: "https://tauri.app/".into(), extrait: "Application logic in Rust & JS, l'app.".into(), contenu: String::new() },
                Resultat { titre: "Tauri (software framework) - Wikipedia".into(), url: "https://en.wikipedia.org/wiki/Tauri_(software_framework)".into(), extrait: "Open-source framework.".into(), contenu: String::new() },
            ]
        );
    }

    #[test]
    fn garde_le_texte_principal_d_une_page() {
        let html = "<html><head><title>T</title><style>p{}</style></head><body><nav>Menu Accueil</nav><SCRIPT>var x='<p>';</SCRIPT><article><h1>Titre</h1><p>Premier&nbsp;paragraphe.</p><aside>Pub</aside><p>Second.</p></article><footer>Mentions</footer></body></html>";
        assert_eq!(texte_page(html, 100), "Titre Premier paragraphe. Second.");
        assert_eq!(texte_page("<body><header>H</header><p>Sans article</p><navigation>reste</navigation></body>", 100), "Sans article reste");
    }

    #[test]
    fn tronque_sur_un_mot() {
        assert_eq!(tronquer("un deux trois quatre", 11), "un deux…");
        assert_eq!(tronquer("court", 11), "court");
        assert_eq!(tronquer("ééééé", 3), "ééé…");
    }

    #[test]
    fn refuse_les_adresses_locales() {
        let publique = |u: &str| adresse_publique(&reqwest::Url::parse(u).unwrap());
        assert!(publique("https://fr.wikipedia.org/wiki/Paris"));
        for u in ["http://localhost:8080/", "http://127.0.0.1/", "http://192.168.1.1/", "http://10.0.0.2/", "http://169.254.169.254/", "http://[::1]/", "http://[fd00::1]/", "http://box.local/", "http://intranet/", "ftp://example.com/", "http://100.64.0.1/"] {
            assert!(!publique(u), "{u}");
        }
    }

    #[test]
    fn page_sans_resultat() {
        assert!(lire_resultats("<html>anomaly</html>").is_empty());
    }

    #[test]
    fn encode_la_recherche_et_refuse_le_vide() {
        assert_eq!(url_recherche(" météo & Paris ").unwrap().as_str(), "https://html.duckduckgo.com/html/?q=m%C3%A9t%C3%A9o+%26+Paris");
        assert!(url_recherche("  ").is_err());
        assert!(url_recherche(&"a".repeat(401)).is_err());
    }
}
