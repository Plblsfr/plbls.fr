use std::{
    collections::{HashMap, HashSet},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

use reqwest::Client as Http;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::youtube::{self, lire_limite};

const ALGORITHME: &str =
    "session_based_days_7500_session_300_contribution_5_threshold_15_limit_50_skip_30";
const REPONSE_MAX: usize = 2 << 20;
const ESSAIS: usize = 3;
const ATTENTE_ESSAI: Duration = Duration::from_secs(5);
const ATTENTE_TOTALE: Duration = Duration::from_secs(20);
const RESULTATS_MAX: usize = 20;
const ASSEZ: usize = 5;
const RECHERCHE_MAX: usize = 25;
const REQUETE_MAX: usize = 100;
const TAILLE_MAX: usize = 500;
const DUREE_VIE: Duration = Duration::from_secs(24 * 3600);
const DUREE_PANNE: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Suggestion {
    pub title: String,
    pub artist: String,
}

pub type Reponse = Option<Vec<Suggestion>>;

#[derive(Deserialize)]
struct Reconnu {
    recording_mbid: String,
    #[serde(default)]
    artist_mbids: Vec<String>,
}

#[derive(Deserialize)]
struct Proche {
    recording_name: String,
    artist_credit_name: String,
}

#[derive(Deserialize)]
struct Radio {
    recording_mbid: String,
}

#[derive(Deserialize)]
struct Nom {
    name: String,
}

#[derive(Deserialize)]
struct Fiche {
    artist: Nom,
    recording: Nom,
}

pub struct Similaires {
    http: Http,
    adresses: OnceLock<(String, String)>,
    cache: Mutex<HashMap<String, (Reponse, Instant)>>,
    tour: tokio::sync::Mutex<()>,
}

impl Similaires {
    pub fn new(http: Http) -> Self {
        Self {
            http,
            adresses: OnceLock::new(),
            cache: Mutex::default(),
            tour: tokio::sync::Mutex::default(),
        }
    }

    pub fn relier(&self, labs: &str, api: &str) {
        self.adresses
            .get_or_init(|| (labs.to_string(), api.to_string()));
    }

    fn labs(&self) -> &str {
        self.adresses.get().map_or("", |(labs, _)| labs)
    }

    fn api(&self) -> &str {
        self.adresses.get().map_or("", |(_, api)| api)
    }

    pub fn en_cache(&self, artiste: &str, titre: &str, maintenant: Instant) -> Option<Reponse> {
        let cache = self.cache.lock().unwrap();
        let (reponse, depuis) = cache.get(&cle(artiste, titre))?;
        let duree = if reponse.is_some() {
            DUREE_VIE
        } else {
            DUREE_PANNE
        };
        (maintenant.saturating_duration_since(*depuis) < duree).then(|| reponse.clone())
    }

    fn ranger(&self, artiste: &str, titre: &str, reponse: Reponse, maintenant: Instant) {
        let mut cache = self.cache.lock().unwrap();
        if cache.len() >= TAILLE_MAX {
            cache.clear();
        }
        cache.insert(cle(artiste, titre), (reponse, maintenant));
    }

    pub async fn chercher(
        &self,
        youtube: Option<&youtube::Client>,
        artiste: &str,
        titre: &str,
    ) -> Reponse {
        let _tour = self.tour.lock().await;
        if let Some(reponse) = self.en_cache(artiste, titre, Instant::now()) {
            return reponse;
        }
        let recherche = async {
            let proches = self.demander(artiste, titre).await?;
            match youtube {
                Some(client) if proches.is_empty() => {
                    self.du_meme_artiste(client, artiste, titre).await
                }
                _ => Ok(proches),
            }
        };
        let reponse = tokio::time::timeout(ATTENTE_TOTALE, recherche)
            .await
            .unwrap_or_else(|_| Err("délai dépassé".into()))
            .inspect_err(|e| tracing::warn!("musique : suggestions : {e}"))
            .ok();
        self.ranger(artiste, titre, reponse.clone(), Instant::now());
        reponse
    }

    async fn demander(&self, artiste: &str, titre: &str) -> Result<Vec<Suggestion>, String> {
        let reconnus: Vec<Reconnu> = self
            .get(
                &format!("{}/acr-lookup/json", self.labs()),
                &[("artist_credit_name", artiste), ("recording_name", titre)],
            )
            .await?;
        let Some(morceau) = reconnus.into_iter().next() else {
            return Ok(vec![]);
        };
        let proches = self.par_morceau(&morceau.recording_mbid).await;
        let assez = proches.as_ref().is_ok_and(|p| p.len() >= ASSEZ);
        let trouves = match morceau.artist_mbids.first() {
            Some(artiste) if !assez => match (proches, self.par_artiste(artiste).await) {
                (Ok(mut p), Ok(a)) => {
                    p.extend(a);
                    p
                }
                (Ok(p), Err(_)) if !p.is_empty() => p,
                (Err(_), Ok(a)) => a,
                (_, Err(e)) => return Err(e),
            },
            _ => proches?,
        };
        let mut vus = HashSet::from([cle(artiste, titre)]);
        Ok(trouves
            .into_iter()
            .filter(|s| !s.title.starts_with('[') && vus.insert(cle(&s.artist, &s.title)))
            .take(RESULTATS_MAX)
            .collect())
    }

    async fn du_meme_artiste(
        &self,
        youtube: &youtube::Client,
        artiste: &str,
        titre: &str,
    ) -> Result<Vec<Suggestion>, String> {
        let mut morceaux = match self.en_cache(artiste, "", Instant::now()) {
            Some(Some(connus)) => connus,
            _ => {
                let q: String = artiste.chars().take(REQUETE_MAX).collect();
                let ids = youtube.rechercher(&q, RECHERCHE_MAX).await?;
                let titres = if ids.is_empty() {
                    vec![]
                } else {
                    youtube.videos(&ids).await?
                };
                let mut vus = HashSet::new();
                let trouves: Vec<Suggestion> = titres
                    .into_iter()
                    .map(|t| nettoyer(&t.artiste, &t.titre))
                    .filter(|(a, t)| compacter(a) == compacter(artiste) && vus.insert(compacter(t)))
                    .map(|(artist, title)| Suggestion { title, artist })
                    .collect();
                self.ranger(artiste, "", Some(trouves.clone()), Instant::now());
                trouves
            }
        };
        morceaux.retain(|s| compacter(&s.title) != compacter(titre));
        Ok(morceaux)
    }

    async fn par_morceau(&self, mbid: &str) -> Result<Vec<Suggestion>, String> {
        let proches: Vec<Proche> = self
            .get(
                &format!("{}/similar-recordings/json", self.labs()),
                &[("recording_mbids", mbid), ("algorithm", ALGORITHME)],
            )
            .await?;
        Ok(proches
            .into_iter()
            .map(|p| Suggestion {
                title: p.recording_name,
                artist: p.artist_credit_name,
            })
            .collect())
    }

    async fn par_artiste(&self, mbid: &str) -> Result<Vec<Suggestion>, String> {
        let radio: HashMap<String, Vec<Radio>> = self
            .get(
                &format!("{}/1/lb-radio/artist/{mbid}", self.api()),
                &[
                    ("mode", "easy"),
                    ("max_similar_artists", "10"),
                    ("max_recordings_per_artist", "1"),
                    ("pop_begin", "90"),
                    ("pop_end", "100"),
                ],
            )
            .await?;
        let ids: Vec<String> = radio
            .into_values()
            .flatten()
            .map(|r| r.recording_mbid)
            .collect();
        if ids.is_empty() {
            return Ok(vec![]);
        }
        let fiches: HashMap<String, Fiche> = self
            .get(
                &format!("{}/1/metadata/recording/", self.api()),
                &[
                    ("recording_mbids", ids.join(",").as_str()),
                    ("inc", "artist"),
                ],
            )
            .await?;
        Ok(fiches
            .into_values()
            .map(|f| Suggestion {
                title: f.recording.name,
                artist: f.artist.name,
            })
            .collect())
    }

    async fn get<T: DeserializeOwned>(
        &self,
        url: &str,
        params: &[(&str, &str)],
    ) -> Result<T, String> {
        let mut erreur = String::new();
        for _ in 0..ESSAIS {
            let envoi = self
                .http
                .get(url)
                .query(params)
                .timeout(ATTENTE_ESSAI)
                .send()
                .await;
            let reponse = match envoi {
                Ok(r) if r.status().is_success() => r,
                Ok(r) => return Err(format!("listenbrainz : statut {}", r.status())),
                Err(e) => {
                    erreur = e.without_url().to_string();
                    continue;
                }
            };
            match lire_limite(reponse, REPONSE_MAX).await {
                Ok(corps) => return serde_json::from_slice(&corps).map_err(|e| e.to_string()),
                Err(e) => erreur = e.without_url().to_string(),
            }
        }
        Err(erreur)
    }
}

fn compacter(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

pub fn cle(artiste: &str, titre: &str) -> String {
    format!("{}\n{}", compacter(artiste), compacter(titre))
}

fn mention_annexe(contenu: &str) -> bool {
    let contenu = contenu.to_lowercase();
    ["feat", "ft."].iter().any(|m| contenu.starts_with(m))
        || [
            "clip", "official", "officiel", "video", "vidéo", "lyric", "paroles", "audio",
            "visuali",
        ]
        .iter()
        .any(|m| contenu.contains(m))
}

fn sans_mentions(titre: &str) -> String {
    let mut sortie = String::new();
    let mut reste = titre;
    while let Some(debut) = reste.find(['(', '[']) {
        let fermant = if reste[debut..].starts_with('(') {
            ')'
        } else {
            ']'
        };
        let Some(fin) = reste[debut..].find(fermant).map(|f| debut + f) else {
            break;
        };
        sortie.push_str(&reste[..debut]);
        if !mention_annexe(reste[debut + 1..fin].trim()) {
            sortie.push_str(&reste[debut..=fin]);
        }
        reste = &reste[fin + 1..];
    }
    sortie.push_str(reste);
    sortie.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn nettoyer(artiste: &str, titre: &str) -> (String, String) {
    let artiste = artiste.trim();
    let artiste = artiste.strip_suffix("VEVO").unwrap_or(artiste).trim();
    let titre = sans_mentions(titre);
    match titre.split_once(" - ") {
        Some((gauche, droite)) if compacter(gauche) == compacter(artiste) => {
            (gauche.trim().to_string(), droite.trim().to_string())
        }
        _ => (artiste.to_string(), titre),
    }
}

#[cfg(test)]
mod tests {
    use super::{DUREE_PANNE, DUREE_VIE, Similaires, Suggestion, nettoyer};
    use estompe_core::testutil::{Faux, faux};
    use serde_json::{Value, json};
    use std::time::{Duration, Instant};

    fn proches(n: usize) -> Value {
        (0..n)
            .map(|i| json!({ "recording_name": format!("Proche {i}"), "artist_credit_name": "Autre", "score": 9 }))
            .collect()
    }

    async fn serveur(nombre: usize) -> Faux {
        faux(move |r| {
            let corps = match r.chemin.as_str() {
                "/acr-lookup/json" if r.query.contains("inconnu") => json!([]),
                "/acr-lookup/json" if r.query.contains("casse") => return (500, vec![]),
                "/acr-lookup/json" => {
                    json!([{ "recording_mbid": "m1", "artist_mbids": ["a1"], "recording_name": "Un" }])
                }
                "/similar-recordings/json" => proches(nombre),
                "/1/lb-radio/artist/a1" => json!({
                    "a1": [{ "recording_mbid": "r1", "similar_artist_name": "Jul" }],
                    "a2": [{ "recording_mbid": "r2", "similar_artist_name": "PLK" }],
                    "a3": []
                }),
                "/1/metadata/recording/" => json!({
                    "r1": { "artist": { "name": "JUL" }, "recording": { "name": "Tchikita" } },
                    "r2": { "artist": { "name": "PLK" }, "recording": { "name": "Petrouchka" } }
                }),
                _ => return (404, vec![]),
            };
            (200, corps.to_string().into_bytes())
        })
        .await
    }

    fn similaires(f: &Faux) -> Similaires {
        let s = Similaires::new(crate::youtube::http_api());
        s.relier(&f.url, &f.url);
        s
    }

    #[test]
    fn nettoyer_retire_les_mentions_et_l_artiste_repete() {
        for (artiste, titre, attendu) in [
            ("Orelsan", "Basique (Clip officiel)", ("Orelsan", "Basique")),
            (
                "DaftPunkVEVO",
                "Daft Punk - One More Time [Official Video]",
                ("Daft Punk", "One More Time"),
            ),
            (
                "Ninho",
                "Lettre (feat. X) (Live)",
                ("Ninho", "Lettre (Live)"),
            ),
            (
                "Queen",
                "Bohemian Rhapsody - Remastered 2011",
                ("Queen", "Bohemian Rhapsody - Remastered 2011"),
            ),
            ("A", "Titre (sans fin", ("A", "Titre (sans fin")),
            ("A", "Été [é] (vidéo)", ("A", "Été [é]")),
        ] {
            let (a, t) = nettoyer(artiste, titre);
            assert_eq!((a.as_str(), t.as_str()), attendu);
        }
    }

    #[tokio::test]
    async fn les_morceaux_proches_suffisent_quand_ils_sont_nombreux() {
        let f = serveur(30).await;
        let s = similaires(&f);
        let r = s.chercher(None, "Artiste", "Proche 0").await.unwrap();
        assert_eq!(r.len(), 20);
        assert_eq!(
            r[0],
            Suggestion {
                title: "Proche 0".into(),
                artist: "Autre".into()
            }
        );
        assert_eq!(f.appels(), 2);
        s.chercher(None, "artiste", "PROCHE 0").await.unwrap();
        assert_eq!(f.appels(), 2);
    }

    #[tokio::test]
    async fn la_recherche_par_artiste_complete_sans_le_morceau_ecoute() {
        let f = serveur(1).await;
        let r = similaires(&f)
            .chercher(None, "Jul", "Tchikita")
            .await
            .unwrap();
        let titres: Vec<_> = r.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(titres, ["Proche 0", "Petrouchka"]);
    }

    #[tokio::test]
    async fn morceau_inconnu_et_panne_sont_distingues_et_retenus() {
        let f = serveur(1).await;
        let s = similaires(&f);
        assert_eq!(s.chercher(None, "A", "inconnu").await, Some(vec![]));
        assert_eq!(s.chercher(None, "A", "casse").await, None);
        assert_eq!(s.chercher(None, "A", "casse").await, None);
        assert_eq!(f.appels(), 2);
        let marge = Duration::from_secs(60);
        let t = Instant::now();
        assert!(s.en_cache("A", "casse", t + DUREE_PANNE - marge).is_some());
        assert!(s.en_cache("A", "casse", t + DUREE_PANNE).is_none());
        assert!(s.en_cache("A", "inconnu", t + DUREE_VIE - marge).is_some());
        assert!(s.en_cache("A", "inconnu", t + DUREE_VIE).is_none());
    }

    #[tokio::test]
    async fn morceau_inconnu_propose_le_meme_artiste_avec_une_seule_recherche() {
        let f = serveur(1).await;
        let youtube = faux(|r| {
            let corps = match r.chemin.as_str() {
                "/search" => json!({ "items": [
                    { "id": { "videoId": "aaaaaaaaaaa" } }, { "id": { "videoId": "bbbbbbbbbbb" } },
                    { "id": { "videoId": "ccccccccccc" } }, { "id": { "videoId": "ddddddddddd" } }
                ] }),
                _ => json!({ "items": [
                    { "id": "aaaaaaaaaaa", "snippet": { "title": "INCONNU", "channelTitle": "Duo & Co - Topic" } },
                    { "id": "bbbbbbbbbbb", "snippet": { "title": "Autre", "channelTitle": "Duo & Co - Topic" } },
                    { "id": "ccccccccccc", "snippet": { "title": "Duo & Co - Autre (Clip officiel)", "channelTitle": "Duo & Co" } },
                    { "id": "ddddddddddd", "snippet": { "title": "Reprise", "channelTitle": "Quelqu'un" } }
                ] }),
            };
            (200, corps.to_string().into_bytes())
        })
        .await;
        let client = crate::youtube::Client::new("k", &youtube.url, crate::youtube::http_api());
        let s = similaires(&f);
        let titres = |r: Option<Vec<Suggestion>>| -> Vec<String> {
            r.unwrap().into_iter().map(|s| s.title).collect()
        };
        let r = s.chercher(Some(&client), "Duo & Co", "inconnu").await;
        assert_eq!(titres(r), ["Autre"]);
        let r = s.chercher(Some(&client), "Duo & Co", "inconnu 2").await;
        assert_eq!(titres(r), ["INCONNU", "Autre"]);
        assert_eq!(youtube.appels(), 2);
        let r = s.chercher(Some(&client), "Jul", "Tchikita").await;
        assert_eq!(titres(r), ["Proche 0", "Petrouchka"]);
        assert_eq!(youtube.appels(), 2);
    }
}
