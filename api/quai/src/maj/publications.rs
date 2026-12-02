use serde::{Deserialize, Serialize};

use super::version::Version;

const PAR_PAGE: usize = 50;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Fichier {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default)]
    pub size: u64,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    assets: Vec<Fichier>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Publication {
    #[serde(serialize_with = "texte")]
    pub version: Version,
    pub tag: String,
    pub published_at: Option<String>,
    pub notes: String,
    pub url: String,
    #[serde(skip)]
    pub fichiers: Vec<Fichier>,
}

fn texte<S: serde::Serializer>(v: &Version, s: S) -> Result<S::Ok, S::Error> {
    s.collect_str(v)
}

impl Publication {
    pub fn fichier(&self, nom: &str) -> Option<&Fichier> {
        self.fichiers.iter().find(|f| f.name == nom)
    }
}

pub fn plus_recentes(json: &[u8], courante: Version) -> Result<Vec<Publication>, String> {
    let releases: Vec<Release> =
        serde_json::from_slice(json).map_err(|e| format!("réponse de GitHub illisible : {e}"))?;
    let mut v: Vec<Publication> = releases
        .into_iter()
        .filter(|r| !r.draft && !r.prerelease)
        .filter_map(|r| {
            let version = Version::du_tag(&r.tag_name)?;
            (version > courante).then(|| Publication {
                version,
                tag: r.tag_name,
                published_at: r.published_at,
                notes: r.body.unwrap_or_default(),
                url: r.html_url,
                fichiers: r.assets,
            })
        })
        .collect();
    v.sort_by_key(|a| std::cmp::Reverse(a.version));
    v.dedup_by(|a, b| a.version == b.version);
    Ok(v)
}

pub async fn lister(
    http: &reqwest::Client,
    api: &str,
    depot: &str,
    courante: Version,
) -> Result<Vec<Publication>, String> {
    let rep = http
        .get(format!("{api}/repos/{depot}/releases?per_page={PAR_PAGE}"))
        .header("accept", "application/vnd.github+json")
        .header("user-agent", "quai")
        .header("x-github-api-version", "2022-11-28")
        .send()
        .await
        .map_err(|e| format!("GitHub injoignable : {e}"))?;
    let statut = rep.status();
    if !statut.is_success() {
        return Err(format!("GitHub répond {statut} à la liste des versions"));
    }
    let corps = rep
        .bytes()
        .await
        .map_err(|e| format!("GitHub : réponse interrompue ({e})"))?;
    plus_recentes(&corps, courante)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn seules_les_versions_publiees_et_plus_recentes_de_quai() {
        let corps = json!([
            {"tag_name": "quai-v0.3.0", "body": "notes 3", "published_at": "2026-12-01T10:00:00Z", "html_url": "https://g/3",
             "assets": [{"name": "SHA256SUMS", "browser_download_url": "https://g/3/SHA256SUMS", "size": 10}]},
            {"tag_name": "quai-v0.4.0", "draft": true},
            {"tag_name": "quai-v0.5.0-rc1"},
            {"tag_name": "quai-v0.6.0", "prerelease": true},
            {"tag_name": "estompe-app-v9.0.0"},
            {"tag_name": "quai-v0.2.1", "body": null},
            {"tag_name": "quai-v0.2.0"},
            {"tag_name": "quai-v0.1.0"}
        ])
        .to_string();
        let v = plus_recentes(corps.as_bytes(), Version(0, 2, 0)).unwrap();
        assert_eq!(
            v.iter().map(|p| p.tag.as_str()).collect::<Vec<_>>(),
            ["quai-v0.3.0", "quai-v0.2.1"]
        );
        assert_eq!(v[0].notes, "notes 3");
        assert_eq!(
            v[0].fichier("SHA256SUMS").unwrap().browser_download_url,
            "https://g/3/SHA256SUMS"
        );
        assert!(v[0].fichier("autre").is_none());
        assert_eq!(v[1].notes, "");
        assert_eq!(
            serde_json::to_value(&v[0]).unwrap(),
            json!({"version": "0.3.0", "tag": "quai-v0.3.0", "published_at": "2026-12-01T10:00:00Z",
                   "notes": "notes 3", "url": "https://g/3"})
        );
        assert!(plus_recentes(b"{}", Version(0, 1, 0)).is_err());
    }
}
