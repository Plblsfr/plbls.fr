use serde_json::Value;

use crate::config::Config;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fiche {
    pub titre: String,
    pub titre_original: Option<String>,
    pub annee: Option<i32>,
    pub resume: Option<String>,
    pub genres: Vec<String>,
    pub affiche: Option<String>,
    pub fond: Option<String>,
    pub duree: Option<f64>,
    pub saisons: Vec<SaisonTmdb>,
    pub tvdb_id: Option<i64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SaisonTmdb {
    pub numero: i32,
    pub titre: String,
    pub episodes: i32,
    pub affiche: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EpisodeTmdb {
    pub numero: i32,
    pub titre: String,
    pub resume: Option<String>,
    pub image: Option<String>,
    pub duree: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Resultat {
    pub genre: &'static str,
    pub tmdb_id: i64,
    pub titre: String,
    pub annee: Option<i32>,
    pub resume: Option<String>,
    pub affiche: Option<String>,
    pub titre_original: Option<String>,
    pub popularite: f64,
    pub genres: Vec<String>,
    pub fond: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Erreur {
    NonConfigure,
    Introuvable,
    Injoignable(String),
}

impl std::fmt::Display for Erreur {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Erreur::NonConfigure => write!(f, "TMDB non configuré"),
            Erreur::Introuvable => write!(f, "titre inconnu de TMDB"),
            Erreur::Injoignable(e) => write!(f, "TMDB injoignable : {e}"),
        }
    }
}

pub struct Tmdb<'a> {
    cfg: &'a Config,
    http: &'a reqwest::Client,
}

fn annee(texte: Option<&str>) -> Option<i32> {
    texte.and_then(|t| t.get(..4)).and_then(|a| a.parse().ok())
}

fn texte(v: &Value, cle: &str) -> Option<String> {
    v[cle]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

fn genres_communs(nom: String) -> Vec<String> {
    let communs: &[&str] = match nom.as_str() {
        "Action & Adventure" => &["Action", "Aventure"],
        "Science-Fiction & Fantastique" => &["Science-Fiction", "Fantastique"],
        "War & Politics" => &["Guerre", "Politique"],
        "Kids" => &["Enfants"],
        "News" => &["Actualités"],
        "Reality" => &["Téléréalité"],
        "Talk" => &["Débats"],
        _ => return vec![nom],
    };
    communs.iter().map(|g| g.to_string()).collect()
}

pub fn chemin_image_valide(chemin: &str) -> bool {
    chemin.len() <= 80
        && chemin.starts_with('/')
        && chemin[1..]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-')
        && !chemin.contains("..")
}

fn image(v: &Value, cle: &str) -> Option<String> {
    texte(v, cle).filter(|c| chemin_image_valide(c))
}

fn resultat(x: &Value, media: &str) -> Option<Resultat> {
    let (genre, titre, original, date) = match media {
        "movie" => ("film", "title", "original_title", "release_date"),
        "tv" => ("serie", "name", "original_name", "first_air_date"),
        _ => return None,
    };
    Some(Resultat {
        genre,
        tmdb_id: x["id"].as_i64()?,
        titre: texte(x, titre)?,
        annee: annee(x[date].as_str()),
        resume: texte(x, "overview"),
        genres: Vec::new(),
        affiche: image(x, "poster_path"),
        fond: image(x, "backdrop_path"),
        titre_original: texte(x, original),
        popularite: x["popularity"].as_f64().unwrap_or(0.0),
    })
}

fn liste<T>(v: &Value, f: impl Fn(&Value) -> Option<T>) -> Vec<T> {
    v.as_array()
        .map(|r| r.iter().filter_map(f).collect())
        .unwrap_or_default()
}

fn resultats(v: &Value) -> Vec<Resultat> {
    liste(&v["results"], |x| resultat(x, x["media_type"].as_str()?))
}

pub const PAGE_MAX: i64 = 500;

pub struct Genres {
    films: Vec<(i64, Vec<String>)>,
    series: Vec<(i64, Vec<String>)>,
}

impl Genres {
    fn de(&self, film: bool) -> &[(i64, Vec<String>)] {
        if film { &self.films } else { &self.series }
    }

    pub fn noms(&self) -> Vec<&str> {
        let mut noms: Vec<&str> = [&self.films, &self.series]
            .into_iter()
            .flatten()
            .flat_map(|(_, n)| n.iter().map(String::as_str))
            .collect();
        noms.sort_by_key(|n| normaliser(n));
        noms.dedup();
        noms
    }

    fn ids(&self, film: bool, nom: &str) -> String {
        self.de(film)
            .iter()
            .filter(|(_, noms)| noms.iter().any(|n| n == nom))
            .map(|(id, _)| id.to_string())
            .collect::<Vec<_>>()
            .join("|")
    }

    fn noms_de(&self, film: bool, ids: &Value) -> Vec<String> {
        liste(ids, Value::as_i64)
            .iter()
            .filter_map(|id| self.de(film).iter().find(|(g, _)| g == id))
            .flat_map(|(_, noms)| noms.clone())
            .collect()
    }
}

#[derive(Clone, Copy)]
pub enum Tri {
    Populaires,
    Notes,
    Recents,
}

pub struct Filtres<'a> {
    pub genre: Option<&'a str>,
    pub annees: Option<(i32, i32)>,
    pub tri: Tri,
    pub page: i64,
}

fn params_decouverte(
    film: bool,
    f: &Filtres,
    genres: &Genres,
    aujourdhui: chrono::NaiveDate,
) -> Option<Vec<(String, String)>> {
    let date = if film {
        "primary_release_date"
    } else {
        "first_air_date"
    };
    let (tri, votes) = match f.tri {
        Tri::Populaires => ("popularity".to_string(), 0),
        Tri::Notes => ("vote_average".to_string(), 300),
        Tri::Recents => (date.to_string(), 10),
    };
    let mut p = vec![
        ("include_adult".to_string(), "false".to_string()),
        ("page".into(), f.page.to_string()),
        ("sort_by".into(), format!("{tri}.desc")),
        ("vote_count.gte".into(), votes.to_string()),
    ];
    match f.genre {
        Some(g) => {
            let ids = genres.ids(film, g);
            if ids.is_empty() {
                return None;
            }
            p.push(("with_genres".into(), ids));
        }
        None if !film => {
            let ids = ["Actualités", "Débats"].map(|g| genres.ids(false, g));
            p.push(("without_genres".into(), ids.join("|")));
        }
        None => {}
    }
    let mut fin = f.annees.map(|(_, a)| format!("{a}-12-31"));
    if matches!(f.tri, Tri::Recents) {
        let jour = aujourdhui.to_string();
        fin = Some(fin.map_or(jour.clone(), |a| a.min(jour)));
    }
    if let Some((de, _)) = f.annees {
        p.push((format!("{date}.gte"), format!("{de}-01-01")));
    }
    if let Some(fin) = fin {
        p.push((format!("{date}.lte"), fin));
    }
    Some(p)
}

pub fn normaliser(texte: &str) -> String {
    let mut sortie = String::new();
    for c in texte.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ñ' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ý' | 'ÿ' => 'y',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        };
        if c != ' ' || !sortie.ends_with(' ') {
            sortie.push(c);
        }
    }
    sortie.trim().to_string()
}

fn pertinent(q: &str, r: &Resultat) -> bool {
    let q = normaliser(q);
    !q.is_empty()
        && [Some(r.titre.as_str()), r.titre_original.as_deref()]
            .into_iter()
            .flatten()
            .any(|t| format!(" {} ", normaliser(t)).contains(&format!(" {q} ")))
}

pub fn correspond(q: &str, resultats: &[Resultat]) -> bool {
    resultats.iter().any(|r| pertinent(q, r))
}

pub fn classer(q: &str, mut resultats: Vec<Resultat>) -> Vec<Resultat> {
    resultats.sort_by(|a, b| {
        pertinent(q, b)
            .cmp(&pertinent(q, a))
            .then(b.popularite.total_cmp(&a.popularite))
    });
    resultats
}

impl<'a> Tmdb<'a> {
    pub fn new(cfg: &'a Config, http: &'a reqwest::Client) -> Self {
        Self { cfg, http }
    }

    pub fn configure(&self) -> bool {
        !self.cfg.tmdb_cle.is_empty()
    }

    async fn lire(&self, chemin: &str, params: &[(&str, &str)]) -> Result<Value, Erreur> {
        if !self.configure() {
            return Err(Erreur::NonConfigure);
        }
        let mut r = self
            .http
            .get(format!("{}/3{chemin}", self.cfg.tmdb_url))
            .query(&[("language", self.cfg.langue.as_str())])
            .query(params);
        let cle = &self.cfg.tmdb_cle;
        r = if cle.starts_with("ey") {
            r.bearer_auth(cle)
        } else {
            r.query(&[("api_key", cle.as_str())])
        };
        let rep = r
            .send()
            .await
            .map_err(|e| Erreur::Injoignable(e.without_url().to_string()))?;
        match rep.status().as_u16() {
            200 => rep
                .json()
                .await
                .map_err(|e| Erreur::Injoignable(e.without_url().to_string())),
            404 => Err(Erreur::Introuvable),
            s => Err(Erreur::Injoignable(format!("HTTP {s}"))),
        }
    }

    fn fiche(v: &Value, film: bool) -> Fiche {
        let (titre, original, date) = if film {
            ("title", "original_title", "release_date")
        } else {
            ("name", "original_name", "first_air_date")
        };
        let duree = if film {
            v["runtime"].as_f64()
        } else {
            v["episode_run_time"]
                .as_array()
                .and_then(|a| a.first())
                .and_then(Value::as_f64)
        };
        Fiche {
            titre: texte(v, titre).unwrap_or_default(),
            titre_original: texte(v, original),
            annee: annee(v[date].as_str()),
            resume: texte(v, "overview"),
            genres: v["genres"]
                .as_array()
                .map(|g| {
                    g.iter()
                        .filter_map(|x| texte(x, "name"))
                        .flat_map(genres_communs)
                        .collect()
                })
                .unwrap_or_default(),
            affiche: image(v, "poster_path"),
            fond: image(v, "backdrop_path"),
            duree: duree.filter(|d| *d > 0.0).map(|m| m * 60.0),
            saisons: v["seasons"]
                .as_array()
                .map(|s| {
                    s.iter()
                        .filter_map(|x| {
                            Some(SaisonTmdb {
                                numero: i32::try_from(x["season_number"].as_i64()?).ok()?,
                                titre: texte(x, "name").unwrap_or_default(),
                                episodes: i32::try_from(x["episode_count"].as_i64().unwrap_or(0))
                                    .unwrap_or(0),
                                affiche: image(x, "poster_path"),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default(),
            tvdb_id: v["external_ids"]["tvdb_id"].as_i64(),
        }
    }

    pub async fn film(&self, id: i64) -> Result<Fiche, Erreur> {
        let v = self.lire(&format!("/movie/{id}"), &[]).await?;
        Ok(Self::fiche(&v, true))
    }

    pub async fn serie(&self, id: i64) -> Result<Fiche, Erreur> {
        let v = self
            .lire(
                &format!("/tv/{id}"),
                &[("append_to_response", "external_ids")],
            )
            .await?;
        Ok(Self::fiche(&v, false))
    }

    pub async fn saison(&self, id: i64, numero: i32) -> Result<Vec<EpisodeTmdb>, Erreur> {
        let v = self.lire(&format!("/tv/{id}/season/{numero}"), &[]).await?;
        Ok(v["episodes"]
            .as_array()
            .map(|e| {
                e.iter()
                    .filter_map(|x| {
                        Some(EpisodeTmdb {
                            numero: i32::try_from(x["episode_number"].as_i64()?).ok()?,
                            titre: texte(x, "name").unwrap_or_default(),
                            resume: texte(x, "overview"),
                            image: image(x, "still_path"),
                            duree: x["runtime"].as_f64().filter(|d| *d > 0.0).map(|m| m * 60.0),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    pub async fn rechercher(&self, q: &str) -> Result<Vec<Resultat>, Erreur> {
        let v = self
            .lire("/search/multi", &[("query", q), ("include_adult", "false")])
            .await?;
        Ok(classer(q, resultats(&v)))
    }

    async fn genres_de(&self, media: &str) -> Result<Vec<(i64, Vec<String>)>, Erreur> {
        let v = self.lire(&format!("/genre/{media}/list"), &[]).await?;
        Ok(liste(&v["genres"], |g| {
            Some((g["id"].as_i64()?, genres_communs(texte(g, "name")?)))
        }))
    }

    pub async fn genres(&self) -> Result<Genres, Erreur> {
        let (films, series) = tokio::try_join!(self.genres_de("movie"), self.genres_de("tv"))?;
        Ok(Genres { films, series })
    }

    pub async fn decouvrir(
        &self,
        film: bool,
        f: &Filtres<'_>,
        genres: &Genres,
    ) -> Result<(Vec<Resultat>, bool), Erreur> {
        let Some(params) = params_decouverte(film, f, genres, chrono::Utc::now().date_naive())
        else {
            return Ok((Vec::new(), false));
        };
        let params: Vec<(&str, &str)> = params
            .iter()
            .map(|(c, v)| (c.as_str(), v.as_str()))
            .collect();
        let media = if film { "movie" } else { "tv" };
        let v = self.lire(&format!("/discover/{media}"), &params).await?;
        let items = liste(&v["results"], |x| {
            let mut r = resultat(x, media)?;
            r.genres = genres.noms_de(film, &x["genre_ids"]);
            Some(r)
        });
        let pages = v["total_pages"].as_i64().unwrap_or(0).min(PAGE_MAX);
        Ok((items, f.page < pages))
    }

    pub async fn corriger(
        &self,
        q: &str,
        mut tous: Vec<Resultat>,
        suggestions: &[String],
    ) -> Vec<Resultat> {
        let mut corriges = Vec::new();
        for s in suggestions
            .iter()
            .filter(|s| normaliser(s) != normaliser(q))
            .take(2)
        {
            match self.rechercher(s).await {
                Ok(r) => corriges.extend(r.into_iter().filter(|x| pertinent(s, x))),
                Err(e) => tracing::warn!("recherche corrigée : {e}"),
            }
        }
        corriges.append(&mut tous);
        let mut vus = std::collections::BTreeSet::new();
        corriges.retain(|r| vus.insert((r.genre, r.tmdb_id)));
        corriges
    }

    pub async fn image(&self, chemin: &str, largeur: u32) -> Result<(String, Vec<u8>), Erreur> {
        if !chemin_image_valide(chemin) {
            return Err(Erreur::Introuvable);
        }
        let taille = match largeur {
            0..=342 => "w342",
            343..=500 => "w500",
            _ => "w1280",
        };
        let rep = self
            .http
            .get(format!("{}/t/p/{taille}{chemin}", self.cfg.tmdb_images))
            .send()
            .await
            .map_err(|e| Erreur::Injoignable(e.without_url().to_string()))?;
        if rep.status().as_u16() == 404 {
            return Err(Erreur::Introuvable);
        }
        if !rep.status().is_success() {
            return Err(Erreur::Injoignable(format!(
                "HTTP {}",
                rep.status().as_u16()
            )));
        }
        let mime = rep
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .filter(|m| matches!(*m, "image/jpeg" | "image/png" | "image/webp"))
            .unwrap_or("image/jpeg")
            .to_string();
        let octets = rep
            .bytes()
            .await
            .map_err(|e| Erreur::Injoignable(e.without_url().to_string()))?;
        if octets.len() > 8 << 20 {
            return Err(Erreur::Injoignable("image trop grosse".into()));
        }
        Ok((mime, octets.to_vec()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn decouverte_genres_annees_et_tris() {
        let g = |id: i64, nom: &str| (id, genres_communs(nom.into()));
        let genres = Genres {
            films: vec![g(1, "Fantastique"), g(2, "Horreur")],
            series: vec![
                g(3, "Science-Fiction & Fantastique"),
                g(4, "News"),
                g(5, "Talk"),
            ],
        };
        assert_eq!(
            genres.noms(),
            [
                "Actualités",
                "Débats",
                "Fantastique",
                "Horreur",
                "Science-Fiction"
            ]
        );
        assert_eq!(
            genres.noms_de(false, &json!([3, 99])),
            ["Science-Fiction", "Fantastique"]
        );
        let jour = chrono::NaiveDate::from_ymd_opt(2026, 12, 27).unwrap();
        let lire = |film, genre, annees, tri| {
            params_decouverte(
                film,
                &Filtres {
                    genre,
                    annees,
                    tri,
                    page: 2,
                },
                &genres,
                jour,
            )
            .map(|p| {
                p.into_iter()
                    .collect::<std::collections::BTreeMap<String, String>>()
            })
        };
        let film = lire(
            true,
            Some("Fantastique"),
            Some((2020, 2026)),
            Tri::Populaires,
        )
        .unwrap();
        assert_eq!(film["with_genres"], "1");
        assert_eq!(film["primary_release_date.gte"], "2020-01-01");
        assert_eq!(film["primary_release_date.lte"], "2026-12-31");
        assert_eq!(film["page"], "2");
        let serie = lire(false, None, Some((2020, 2026)), Tri::Recents).unwrap();
        assert_eq!(serie["without_genres"], "4|5");
        assert_eq!(serie["first_air_date.lte"], "2026-12-27");
        assert_eq!(serie["sort_by"], "first_air_date.desc");
        assert!(lire(false, Some("Horreur"), None, Tri::Notes).is_none());
        assert!(
            !lire(true, None, None, Tri::Notes)
                .unwrap()
                .contains_key("without_genres")
        );
    }

    #[test]
    fn genres_des_series_nommes_comme_ceux_des_films() {
        let f = Tmdb::fiche(
            &json!({"name": "La Série", "genres": [{"name": "Science-Fiction & Fantastique"}, {"name": "Drame"}, {"name": "Kids"}]}),
            false,
        );
        assert_eq!(
            f.genres,
            ["Science-Fiction", "Fantastique", "Drame", "Enfants"]
        );
    }

    #[test]
    fn fiche_de_film_et_de_serie() {
        let f = Tmdb::fiche(
            &json!({"title": "Le Film", "original_title": "The Film", "release_date": "2021-05-02",
                    "overview": "", "genres": [{"name": "Drame"}], "poster_path": "/a.jpg",
                    "backdrop_path": "javascript:x", "runtime": 100}),
            true,
        );
        assert_eq!(f.titre, "Le Film");
        assert_eq!(f.annee, Some(2021));
        assert_eq!(f.resume, None);
        assert_eq!(f.affiche.as_deref(), Some("/a.jpg"));
        assert_eq!(f.fond, None);
        assert_eq!(f.duree, Some(6000.0));
        let s = Tmdb::fiche(
            &json!({"name": "S", "first_air_date": "2019", "seasons": [
                {"season_number": 0, "name": "Bonus", "episode_count": 2},
                {"season_number": 1, "name": "Saison 1", "episode_count": 8, "poster_path": "/s1.jpg"}],
                "external_ids": {"tvdb_id": 42}}),
            false,
        );
        assert_eq!(s.saisons.len(), 2);
        assert_eq!(s.saisons[1].episodes, 8);
        assert_eq!(s.tvdb_id, Some(42));
    }

    fn res(titre: &str, original: Option<&str>, popularite: f64) -> Resultat {
        Resultat {
            genre: "serie",
            tmdb_id: 0,
            titre: titre.into(),
            annee: None,
            resume: None,
            affiche: None,
            titre_original: original.map(String::from),
            popularite,
            genres: Vec::new(),
            fond: None,
        }
    }

    #[test]
    fn normalisation() {
        assert_eq!(normaliser("  L'Été  à   Paris! "), "l ete a paris");
        assert_eq!(normaliser("Marvel's Daredevil"), "marvel s daredevil");
    }

    #[test]
    fn titres_pertinents_et_populaires_en_tete() {
        let r = classer(
            "punisher",
            vec![
                res("Kidou Senshi", Some("Punisher Gundam"), 3.0),
                res("Punishers", None, 50.0),
                res("Marvel's The Punisher", None, 80.0),
                res("Punisher", Some("パニッシャー"), 1.5),
                res("The Punisher", None, 40.0),
            ],
        );
        let titres: Vec<&str> = r.iter().map(|x| x.titre.as_str()).collect();
        assert_eq!(
            titres,
            [
                "Marvel's The Punisher",
                "The Punisher",
                "Kidou Senshi",
                "Punisher",
                "Punishers"
            ]
        );
        assert!(correspond("Punisher", &r));
        assert!(!correspond("dardevil", &[res("Dark Devil", None, 9.0)]));
        assert!(!correspond(" ", &r));
    }

    #[test]
    fn chemins_d_image() {
        assert!(chemin_image_valide("/abc-DEF_1.jpg"));
        for c in ["abc.jpg", "/../x", "/a/b.jpg", "/a?b", "", "/x y.jpg"] {
            assert!(!chemin_image_valide(c), "{c}");
        }
    }
}
