use std::{
    collections::{BTreeSet, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use chacha20poly1305::{
    XChaCha20Poly1305,
    aead::{Generate, Key},
};
use chrono::{DateTime, Utc};
use fastcdc::v2020::StreamCDC;
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use tokio::io::AsyncWriteExt;
use zeroize::Zeroizing;

use super::{
    depuis_hex, hex,
    stockage::{ErreurStockage, Stockage},
};
use crate::coffre::{chiffrement::Coffre, cle::CleMaitresse};

pub const TAILLE_MIN: usize = 256 * 1024;
pub const TAILLE_MOYENNE: usize = 1024 * 1024;
pub const TAILLE_MAX: usize = 4 * 1024 * 1024;
const NIVEAU_ZSTD: i32 = 3;
const VERSION: u32 = 1;
const CONTROLE: &[u8] = b"quai:sauvegarde:controle:v1";
const DOMAINE_BLOC: &[u8] = b"sauvegarde/bloc";
const DOMAINE_MANIFESTE: &[u8] = b"sauvegarde/manifeste";
const DOMAINE_CONTROLE: &[u8] = b"sauvegarde/controle";
const DOMAINE_ID: &[u8] = b"sauvegarde/id";
const DOMAINE_EMPREINTE: &[u8] = b"sauvegarde/empreinte";

#[derive(Debug)]
pub enum ErreurDepot {
    Stockage(ErreurStockage),
    CleIncorrecte,
    NonInitialise,
    Introuvable(String),
    Corrompu(String),
    Invalide(String),
    Fichier(String),
}

impl std::fmt::Display for ErreurDepot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErreurDepot::Stockage(e) => write!(f, "{e}"),
            ErreurDepot::CleIncorrecte => {
                f.write_str("la clé de sauvegarde ne correspond pas au dépôt")
            }
            ErreurDepot::NonInitialise => f.write_str("dépôt de sauvegarde non initialisé"),
            ErreurDepot::Introuvable(m) => write!(f, "introuvable : {m}"),
            ErreurDepot::Corrompu(m) => write!(f, "dépôt corrompu : {m}"),
            ErreurDepot::Invalide(m) => write!(f, "invalide : {m}"),
            ErreurDepot::Fichier(m) => write!(f, "fichier : {m}"),
        }
    }
}

impl std::error::Error for ErreurDepot {}

impl From<ErreurStockage> for ErreurDepot {
    fn from(e: ErreurStockage) -> Self {
        ErreurDepot::Stockage(e)
    }
}

type Res<T> = Result<T, ErreurDepot>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Genre {
    #[serde(rename = "postgres")]
    Postgres,
    #[serde(rename = "volume")]
    Volume,
    #[serde(rename = "etat")]
    Etat,
}

impl Genre {
    pub fn texte(self) -> &'static str {
        match self {
            Genre::Postgres => "postgres",
            Genre::Volume => "volume",
            Genre::Etat => "etat",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Element {
    pub nom: String,
    pub genre: Genre,
    pub source: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifesteElement {
    pub nom: String,
    pub genre: Genre,
    pub taille: u64,
    pub taille_envoyee: u64,
    pub blocs: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifeste {
    pub version: u32,
    pub id: String,
    pub cible: String,
    pub date: DateTime<Utc>,
    pub taille_totale: u64,
    pub taille_envoyee: u64,
    pub elements: Vec<ManifesteElement>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElementEnvoye {
    pub element: ManifesteElement,
    pub blocs_nouveaux: u64,
    pub blocs_reutilises: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ResumeElement {
    pub nom: String,
    pub genre: Genre,
    pub taille: u64,
    pub taille_envoyee: u64,
    pub blocs_nouveaux: u64,
    pub blocs_reutilises: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Resume {
    pub id: String,
    pub cible: String,
    pub date: DateTime<Utc>,
    pub taille_totale: u64,
    pub taille_envoyee: u64,
    pub blocs_nouveaux: u64,
    pub blocs_reutilises: u64,
    pub elements: Vec<ResumeElement>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Initialisation {
    Cree,
    Existant,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Verification {
    pub blocs: u64,
    pub manquants: Vec<String>,
    pub alteres: Vec<String>,
}

impl Verification {
    pub fn intacte(&self) -> bool {
        self.manquants.is_empty() && self.alteres.is_empty()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Liberation {
    pub blocs: u64,
    pub taille: u64,
}

#[derive(Serialize, Deserialize)]
struct Config {
    version: u32,
    id: String,
    controle: String,
}

pub fn generer_cle() -> Zeroizing<[u8; 32]> {
    let mut alea = Key::<XChaCha20Poly1305>::generate();
    let mut cle = Zeroizing::new([0u8; 32]);
    cle.copy_from_slice(alea.as_slice());
    zeroize::Zeroize::zeroize(alea.as_mut_slice());
    cle
}

fn alea_hex(n: usize) -> String {
    hex(&generer_cle()[..n])
}

pub fn empreinte_cle(cle: &[u8; 32]) -> String {
    let coffre = Coffre::new(&CleMaitresse::depuis_octets(*cle));
    hex(&coffre.cle_derivee(DOMAINE_EMPREINTE)[..8])
}

pub fn id_instantane(date: DateTime<Utc>) -> String {
    format!("{}-{}", date.format("%Y%m%dT%H%M%SZ"), alea_hex(4))
}

fn nom_valide(n: &str, max: usize) -> bool {
    !n.is_empty()
        && n.len() <= max
        && n != "."
        && n != ".."
        && n.bytes()
            .all(|o| o.is_ascii_alphanumeric() || matches!(o, b'-' | b'_' | b'.'))
}

fn id_bloc_valide(id: &str) -> bool {
    id.len() == 64 && id.bytes().all(|o| matches!(o, b'0'..=b'9' | b'a'..=b'f'))
}

fn verifier_cible(cible: &str) -> Res<()> {
    if nom_valide(cible, 128) {
        Ok(())
    } else {
        Err(ErreurDepot::Invalide(format!("cible « {cible} »")))
    }
}

fn verifier_id(id: &str) -> Res<()> {
    if nom_valide(id, 64) {
        Ok(())
    } else {
        Err(ErreurDepot::Invalide(format!("instantané « {id} »")))
    }
}

struct Interne {
    stockage: Arc<dyn Stockage>,
    prefixe: String,
    coffre: Coffre,
    cle_id: Zeroizing<[u8; 32]>,
}

#[derive(Clone)]
pub struct Depot(Arc<Interne>);

impl std::fmt::Debug for Depot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Depot")
            .field("prefixe", &self.0.prefixe)
            .finish_non_exhaustive()
    }
}

impl Depot {
    pub fn new(stockage: Arc<dyn Stockage>, prefixe: &str, cle: Zeroizing<[u8; 32]>) -> Res<Self> {
        let prefixe = prefixe.trim_matches('/');
        if !prefixe.is_empty() && !prefixe.split('/').all(|s| nom_valide(s, 128)) {
            return Err(ErreurDepot::Invalide("préfixe".into()));
        }
        let coffre = Coffre::new(&CleMaitresse::depuis_octets(*cle));
        let cle_id = coffre.cle_derivee(DOMAINE_ID);
        Ok(Self(Arc::new(Interne {
            stockage,
            prefixe: prefixe.to_string(),
            coffre,
            cle_id,
        })))
    }

    pub fn prefixe(&self) -> &str {
        &self.0.prefixe
    }

    fn cle(&self, suffixe: &str) -> String {
        if self.0.prefixe.is_empty() {
            suffixe.to_string()
        } else {
            format!("{}/{suffixe}", self.0.prefixe)
        }
    }

    fn cle_bloc(&self, id: &str) -> String {
        self.cle(&format!("blocs/{}/{id}", &id[..2]))
    }

    fn cle_manifeste(&self, cible: &str, id: &str) -> String {
        self.cle(&format!("instantanes/{cible}/{id}"))
    }

    fn id_bloc(&self, clair: &[u8]) -> String {
        let mut m = Hmac::<Sha256>::new_from_slice(self.0.cle_id.as_slice()).expect("clé HMAC");
        m.update(clair);
        hex(&m.finalize().into_bytes())
    }

    fn sceller_bloc(&self, id: &str, clair: &[u8]) -> Res<Vec<u8>> {
        let compresse = zstd::bulk::compress(clair, NIVEAU_ZSTD)
            .map_err(|e| ErreurDepot::Fichier(format!("compression : {e}")))?;
        Ok(self
            .0
            .coffre
            .sceller(&[DOMAINE_BLOC], id.as_bytes(), &compresse))
    }

    fn ouvrir_bloc(&self, id: &str, octets: &[u8]) -> Option<Vec<u8>> {
        let compresse = self
            .0
            .coffre
            .ouvrir(&[DOMAINE_BLOC], id.as_bytes(), octets)
            .ok()?;
        let clair = zstd::bulk::decompress(&compresse, TAILLE_MAX).ok()?;
        (self.id_bloc(&clair) == id).then_some(clair)
    }

    async fn lire_config(&self) -> Res<Option<Config>> {
        let Some(octets) = self.0.stockage.lire(&self.cle("config")).await? else {
            return Ok(None);
        };
        let c: Config = serde_json::from_slice(&octets)
            .map_err(|_| ErreurDepot::Corrompu("config illisible".into()))?;
        if c.version != VERSION {
            return Err(ErreurDepot::Invalide(format!(
                "version de dépôt {} non prise en charge",
                c.version
            )));
        }
        Ok(Some(c))
    }

    fn controler(&self, c: &Config) -> Res<()> {
        let scelle = depuis_hex(&c.controle)
            .ok_or_else(|| ErreurDepot::Corrompu("config illisible".into()))?;
        match self
            .0
            .coffre
            .ouvrir(&[DOMAINE_CONTROLE], c.id.as_bytes(), &scelle)
        {
            Ok(clair) if clair.as_slice() == CONTROLE => Ok(()),
            _ => Err(ErreurDepot::CleIncorrecte),
        }
    }

    pub async fn initialiser(&self) -> Res<Initialisation> {
        if let Some(c) = self.lire_config().await? {
            self.controler(&c)?;
            return Ok(Initialisation::Existant);
        }
        let id = alea_hex(16);
        let controle = hex(&self
            .0
            .coffre
            .sceller(&[DOMAINE_CONTROLE], id.as_bytes(), CONTROLE));
        let c = Config {
            version: VERSION,
            id,
            controle,
        };
        let octets = serde_json::to_vec(&c).expect("config JSON");
        self.0.stockage.mettre(&self.cle("config"), octets).await?;
        Ok(Initialisation::Cree)
    }

    pub async fn verifier_cle(&self) -> Res<()> {
        let c = self
            .lire_config()
            .await?
            .ok_or(ErreurDepot::NonInitialise)?;
        self.controler(&c)
    }

    async fn blocs_presents(&self) -> Res<Vec<(String, u64)>> {
        let prefixe = self.cle("blocs/");
        Ok(self
            .0
            .stockage
            .lister(&prefixe)
            .await?
            .into_iter()
            .filter_map(|o| {
                let id = o.cle.rsplit('/').next()?.to_string();
                (id_bloc_valide(&id) && o.cle == self.cle_bloc(&id)).then_some((id, o.taille))
            })
            .collect())
    }

    pub async fn occupation(&self) -> Res<u64> {
        let prefixe = if self.0.prefixe.is_empty() {
            String::new()
        } else {
            self.cle("")
        };
        Ok(self
            .0
            .stockage
            .lister(&prefixe)
            .await?
            .iter()
            .map(|o| o.taille)
            .sum())
    }

    pub async fn session(&self) -> Res<Session> {
        self.verifier_cle().await?;
        let connus = self
            .blocs_presents()
            .await?
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        Ok(Session {
            depot: self.clone(),
            connus: Arc::new(Mutex::new(connus)),
        })
    }

    pub async fn ecrire_instantane(
        &self,
        cible: &str,
        date: DateTime<Utc>,
        elements: &[Element],
    ) -> Res<Resume> {
        let session = self.session().await?;
        let mut envoyes = Vec::with_capacity(elements.len());
        for e in elements {
            envoyes.push(session.envoyer(e).await?);
        }
        session.sceller(cible, date, envoyes).await
    }

    pub async fn instantanes(&self, cible: Option<&str>) -> Res<Vec<Manifeste>> {
        if let Some(c) = cible {
            verifier_cible(c)?;
        }
        let racine = self.cle("instantanes/");
        let prefixe = match cible {
            Some(c) => format!("{racine}{c}/"),
            None => racine.clone(),
        };
        let mut manifestes = Vec::new();
        for o in self.0.stockage.lister(&prefixe).await? {
            let reste = o.cle.strip_prefix(&racine).unwrap_or_default();
            let Some((c, id)) = reste.split_once('/') else {
                return Err(ErreurDepot::Corrompu(format!("objet inattendu {}", o.cle)));
            };
            manifestes.push(self.manifeste(c, id).await?);
        }
        manifestes.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.id.cmp(&b.id)));
        Ok(manifestes)
    }

    pub async fn manifeste(&self, cible: &str, id: &str) -> Res<Manifeste> {
        verifier_cible(cible)?;
        verifier_id(id)?;
        let octets = self
            .0
            .stockage
            .lire(&self.cle_manifeste(cible, id))
            .await?
            .ok_or_else(|| ErreurDepot::Introuvable(format!("instantané {cible}/{id}")))?;
        let associees = format!("{cible}/{id}");
        let clair = self
            .0
            .coffre
            .ouvrir(&[DOMAINE_MANIFESTE], associees.as_bytes(), &octets)
            .map_err(|_| ErreurDepot::Corrompu(format!("manifeste {cible}/{id} indéchiffrable")))?;
        let m: Manifeste = serde_json::from_slice(&clair)
            .map_err(|_| ErreurDepot::Corrompu(format!("manifeste {cible}/{id} illisible")))?;
        if m.id != id || m.cible != cible || m.version != VERSION {
            return Err(ErreurDepot::Corrompu(format!(
                "manifeste {cible}/{id} incohérent"
            )));
        }
        Ok(m)
    }

    pub async fn supprimer_instantane(&self, cible: &str, id: &str) -> Res<()> {
        verifier_cible(cible)?;
        verifier_id(id)?;
        Ok(self
            .0
            .stockage
            .supprimer(&self.cle_manifeste(cible, id))
            .await?)
    }

    pub async fn restaurer(
        &self,
        cible: &str,
        id: &str,
        element: &str,
        destination: &Path,
    ) -> Res<u64> {
        let m = self.manifeste(cible, id).await?;
        let e = m
            .elements
            .iter()
            .find(|e| e.nom == element)
            .ok_or_else(|| {
                ErreurDepot::Introuvable(format!("élément « {element} » de {cible}/{id}"))
            })?;
        let resultat = self.restaurer_vers(e, destination).await;
        if resultat.is_err() {
            let _ = tokio::fs::remove_file(destination).await;
        }
        resultat
    }

    async fn restaurer_vers(&self, e: &ManifesteElement, destination: &Path) -> Res<u64> {
        let fichier = |err: std::io::Error| {
            ErreurDepot::Fichier(format!("{} : {err}", destination.display()))
        };
        let mut f = tokio::fs::File::create(destination)
            .await
            .map_err(fichier)?;
        let mut taille = 0u64;
        for id in &e.blocs {
            if !id_bloc_valide(id) {
                return Err(ErreurDepot::Corrompu(format!(
                    "id de bloc invalide dans {}",
                    e.nom
                )));
            }
            let octets = self
                .0
                .stockage
                .lire(&self.cle_bloc(id))
                .await?
                .ok_or_else(|| ErreurDepot::Corrompu(format!("bloc {id} manquant")))?;
            let depot = self.clone();
            let id_ = id.clone();
            let clair = tokio::task::spawn_blocking(move || depot.ouvrir_bloc(&id_, &octets))
                .await
                .map_err(|_| ErreurDepot::Fichier("tâche interrompue".into()))?
                .ok_or_else(|| ErreurDepot::Corrompu(format!("bloc {id} altéré")))?;
            f.write_all(&clair).await.map_err(fichier)?;
            taille += clair.len() as u64;
        }
        f.flush().await.map_err(fichier)?;
        f.sync_all().await.map_err(fichier)?;
        if taille != e.taille {
            return Err(ErreurDepot::Corrompu(format!(
                "taille restaurée de {} incohérente",
                e.nom
            )));
        }
        Ok(taille)
    }

    fn ids_uniques(m: &Manifeste) -> BTreeSet<&str> {
        m.elements
            .iter()
            .flat_map(|e| e.blocs.iter().map(String::as_str))
            .collect()
    }

    pub async fn verifier_leger(&self, cible: &str, id: &str) -> Res<Verification> {
        let m = self.manifeste(cible, id).await?;
        let presents: HashSet<String> = self
            .blocs_presents()
            .await?
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        let ids = Self::ids_uniques(&m);
        Ok(Verification {
            blocs: ids.len() as u64,
            manquants: ids
                .into_iter()
                .filter(|id| !presents.contains(*id))
                .map(str::to_string)
                .collect(),
            alteres: Vec::new(),
        })
    }

    pub async fn verifier_complet(&self, cible: &str, id: &str) -> Res<Verification> {
        let m = self.manifeste(cible, id).await?;
        let ids = Self::ids_uniques(&m);
        let mut v = Verification {
            blocs: ids.len() as u64,
            ..Verification::default()
        };
        for id in ids {
            if !id_bloc_valide(id) {
                v.alteres.push(id.to_string());
                continue;
            }
            let Some(octets) = self.0.stockage.lire(&self.cle_bloc(id)).await? else {
                v.manquants.push(id.to_string());
                continue;
            };
            let depot = self.clone();
            let id_ = id.to_string();
            let intact =
                tokio::task::spawn_blocking(move || depot.ouvrir_bloc(&id_, &octets).is_some())
                    .await
                    .map_err(|_| ErreurDepot::Fichier("tâche interrompue".into()))?;
            if !intact {
                v.alteres.push(id.to_string());
            }
        }
        Ok(v)
    }

    pub async fn ramasser(&self) -> Res<Liberation> {
        let manifestes = self.instantanes(None).await?;
        let references: HashSet<&str> = manifestes.iter().flat_map(Self::ids_uniques).collect();
        let mut l = Liberation::default();
        for (id, taille) in self.blocs_presents().await? {
            if !references.contains(id.as_str()) {
                self.0.stockage.supprimer(&self.cle_bloc(&id)).await?;
                l.blocs += 1;
                l.taille += taille;
            }
        }
        Ok(l)
    }
}

struct Morceau {
    id: String,
    taille: u64,
    scelle: Option<Vec<u8>>,
}

pub struct Session {
    depot: Depot,
    connus: Arc<Mutex<HashSet<String>>>,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("depot", &self.depot)
            .finish_non_exhaustive()
    }
}

impl Session {
    pub async fn envoyer(&self, element: &Element) -> Res<ElementEnvoye> {
        if element.nom.is_empty()
            || element.nom.len() > 255
            || element.nom.chars().any(char::is_control)
        {
            return Err(ErreurDepot::Invalide(format!(
                "nom d'élément « {} »",
                element.nom
            )));
        }
        let (tx, mut rx) = tokio::sync::mpsc::channel::<Res<Morceau>>(2);
        let source = element.source.clone();
        let depot = self.depot.clone();
        let connus = self.connus.clone();
        tokio::task::spawn_blocking(move || {
            let erreur = |e: &dyn std::fmt::Display| {
                ErreurDepot::Fichier(format!("{} : {e}", source.display()))
            };
            let f = match std::fs::File::open(&source) {
                Ok(f) => f,
                Err(e) => {
                    let _ = tx.blocking_send(Err(erreur(&e)));
                    return;
                }
            };
            let mut vus: HashSet<String> = HashSet::new();
            for morceau in StreamCDC::new(f, TAILLE_MIN, TAILLE_MOYENNE, TAILLE_MAX) {
                let m = morceau.map_err(|e| erreur(&e)).and_then(|c| {
                    let id = depot.id_bloc(&c.data);
                    let neuf = !vus.contains(&id) && !connus.lock().expect("verrou").contains(&id);
                    let scelle = if neuf {
                        vus.insert(id.clone());
                        Some(depot.sceller_bloc(&id, &c.data)?)
                    } else {
                        None
                    };
                    Ok(Morceau {
                        id,
                        taille: c.length as u64,
                        scelle,
                    })
                });
                let fin = m.is_err();
                if tx.blocking_send(m).is_err() || fin {
                    return;
                }
            }
        });
        let mut e = ManifesteElement {
            nom: element.nom.clone(),
            genre: element.genre,
            taille: 0,
            taille_envoyee: 0,
            blocs: Vec::new(),
        };
        let (mut nouveaux, mut reutilises) = (0, 0);
        while let Some(m) = rx.recv().await {
            let m = m?;
            match m.scelle {
                Some(octets) => {
                    let n = octets.len() as u64;
                    self.depot
                        .0
                        .stockage
                        .mettre(&self.depot.cle_bloc(&m.id), octets)
                        .await?;
                    self.connus.lock().expect("verrou").insert(m.id.clone());
                    e.taille_envoyee += n;
                    nouveaux += 1;
                }
                None => reutilises += 1,
            }
            e.taille += m.taille;
            e.blocs.push(m.id);
        }
        Ok(ElementEnvoye {
            element: e,
            blocs_nouveaux: nouveaux,
            blocs_reutilises: reutilises,
        })
    }

    pub async fn sceller(
        &self,
        cible: &str,
        date: DateTime<Utc>,
        elements: Vec<ElementEnvoye>,
    ) -> Res<Resume> {
        verifier_cible(cible)?;
        if elements.is_empty() {
            return Err(ErreurDepot::Invalide("instantané sans élément".into()));
        }
        let mut noms = HashSet::new();
        if !elements.iter().all(|e| noms.insert(e.element.nom.as_str())) {
            return Err(ErreurDepot::Invalide("noms d'éléments en double".into()));
        }
        let id = id_instantane(date);
        let m = Manifeste {
            version: VERSION,
            id: id.clone(),
            cible: cible.to_string(),
            date,
            taille_totale: elements.iter().map(|e| e.element.taille).sum(),
            taille_envoyee: elements.iter().map(|e| e.element.taille_envoyee).sum(),
            elements: elements.iter().map(|e| e.element.clone()).collect(),
        };
        let clair = Zeroizing::new(serde_json::to_vec(&m).expect("manifeste JSON"));
        let associees = format!("{cible}/{id}");
        let scelle =
            self.depot
                .0
                .coffre
                .sceller(&[DOMAINE_MANIFESTE], associees.as_bytes(), &clair);
        self.depot
            .0
            .stockage
            .mettre(&self.depot.cle_manifeste(cible, &id), scelle)
            .await?;
        Ok(Resume {
            id,
            cible: m.cible,
            date,
            taille_totale: m.taille_totale,
            taille_envoyee: m.taille_envoyee,
            blocs_nouveaux: elements.iter().map(|e| e.blocs_nouveaux).sum(),
            blocs_reutilises: elements.iter().map(|e| e.blocs_reutilises).sum(),
            elements: elements
                .into_iter()
                .map(|e| ResumeElement {
                    nom: e.element.nom,
                    genre: e.element.genre,
                    taille: e.element.taille,
                    taille_envoyee: e.element.taille_envoyee,
                    blocs_nouveaux: e.blocs_nouveaux,
                    blocs_reutilises: e.blocs_reutilises,
                })
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sauvegarde::stockage::StockageMemoire;

    fn pseudo_aleatoire(graine: u64, n: usize) -> Vec<u8> {
        let mut x = graine.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut v = Vec::with_capacity(n + 8);
        while v.len() < n {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            v.extend_from_slice(&x.to_le_bytes());
        }
        v.truncate(n);
        v
    }

    fn cle(o: u8) -> Zeroizing<[u8; 32]> {
        Zeroizing::new([o; 32])
    }

    async fn depot(o: u8) -> (Arc<StockageMemoire>, Depot) {
        let s = Arc::new(StockageMemoire::new());
        let d = Depot::new(s.clone(), "/quai/vps1/", cle(o)).unwrap();
        assert_eq!(d.initialiser().await.unwrap(), Initialisation::Cree);
        (s, d)
    }

    fn ecrire(dossier: &Path, nom: &str, octets: &[u8]) -> PathBuf {
        let p = dossier.join(nom);
        std::fs::write(&p, octets).unwrap();
        p
    }

    fn el(nom: &str, genre: Genre, source: PathBuf) -> Element {
        Element {
            nom: nom.into(),
            genre,
            source,
        }
    }

    fn contient(foin: &[u8], aiguille: &[u8]) -> bool {
        foin.windows(aiguille.len()).any(|w| w == aiguille)
    }

    #[tokio::test]
    async fn aller_retour_gros_fichier() {
        let (s, d) = depot(1).await;
        let dossier = tempfile::tempdir().unwrap();
        let donnees = pseudo_aleatoire(42, 6 * 1024 * 1024 + 12345);
        let petit = b"base_comptes_clients contenu tres lisible".repeat(1000);
        let a = ecrire(dossier.path(), "a.dump", &donnees);
        let b = ecrire(dossier.path(), "b.tar", &petit);
        let v = ecrire(dossier.path(), "vide", b"");
        let date = DateTime::parse_from_rfc3339("2026-03-04T05:06:07Z")
            .unwrap()
            .with_timezone(&Utc);
        let r = d
            .ecrire_instantane(
                "pg",
                date,
                &[
                    el("comptes", Genre::Postgres, a),
                    el("donnees", Genre::Volume, b),
                    el("rien", Genre::Etat, v),
                ],
            )
            .await
            .unwrap();
        assert!(
            r.id.starts_with("20260304T050607Z-") && r.id.len() == 25,
            "{}",
            r.id
        );
        assert_eq!(r.taille_totale, (donnees.len() + petit.len()) as u64);
        assert!(r.blocs_nouveaux >= 3);
        assert_eq!(r.elements.len(), 3);
        assert!(r.elements[1].taille_envoyee < petit.len() as u64 / 10);
        let ms = d.instantanes(Some("pg")).await.unwrap();
        assert_eq!(ms.len(), 1);
        assert_eq!(ms[0].id, r.id);
        assert_eq!(ms[0].date, date);
        assert_eq!(ms[0].elements[0].genre, Genre::Postgres);
        assert_eq!(d.instantanes(None).await.unwrap(), ms);
        assert!(d.instantanes(Some("autre")).await.unwrap().is_empty());
        for (nom, attendu) in [
            ("comptes", &donnees),
            ("donnees", &petit),
            ("rien", &Vec::new()),
        ] {
            let sortie = dossier.path().join(format!("{nom}.restaure"));
            let n = d.restaurer("pg", &r.id, nom, &sortie).await.unwrap();
            assert_eq!(n, attendu.len() as u64);
            assert!(std::fs::read(&sortie).unwrap() == *attendu, "{nom}");
        }
        assert!(matches!(
            d.restaurer("pg", &r.id, "absent", &dossier.path().join("x"))
                .await,
            Err(ErreurDepot::Introuvable(_))
        ));
        let v = d.verifier_complet("pg", &r.id).await.unwrap();
        assert!(v.intacte() && v.blocs >= 3);
        assert!(d.verifier_leger("pg", &r.id).await.unwrap().intacte());
        for (k, o) in s.objets() {
            assert!(!contient(&o, b"base_comptes"), "{k}");
            assert!(!contient(&o, &donnees[1_000_000..1_000_064]), "{k}");
            assert!(!contient(&o, b"comptes"), "{k}");
            assert!(k.starts_with("quai/vps1/"), "{k}");
        }
        let config = String::from_utf8(s.objets()["quai/vps1/config"].clone()).unwrap();
        assert!(!config.contains("comptes") && !config.contains("pg"));
        assert!(d.occupation().await.unwrap() > 0);
    }

    #[tokio::test]
    async fn deduplication() {
        let (s, d) = depot(2).await;
        let dossier = tempfile::tempdir().unwrap();
        let mut donnees = pseudo_aleatoire(7, 8 * 1024 * 1024);
        let f = ecrire(dossier.path(), "dump", &donnees);
        let date = Utc::now();
        let r1 = d
            .ecrire_instantane("pg", date, &[el("db", Genre::Postgres, f.clone())])
            .await
            .unwrap();
        assert!(r1.taille_envoyee > 7 * 1024 * 1024);
        assert_eq!(r1.blocs_reutilises, 0);
        let blocs_avant = s.objets().len();
        donnees[4 * 1024 * 1024..4 * 1024 * 1024 + 100].fill(0);
        std::fs::write(&f, &donnees).unwrap();
        let session = d.session().await.unwrap();
        let e = session
            .envoyer(&el("db", Genre::Postgres, f.clone()))
            .await
            .unwrap();
        let echec = session
            .envoyer(&el("autre", Genre::Volume, dossier.path().join("absent")))
            .await;
        assert!(matches!(echec, Err(ErreurDepot::Fichier(_))));
        let r2 = session.sceller("pg", date, vec![e]).await.unwrap();
        assert!(
            r2.taille_envoyee < r1.taille_envoyee / 3,
            "{} / {}",
            r2.taille_envoyee,
            r1.taille_envoyee
        );
        assert!(r2.blocs_reutilises >= 3);
        assert!(r2.blocs_nouveaux <= 2);
        assert!(s.objets().len() <= blocs_avant + 3);
        let r3 = d
            .ecrire_instantane("pg", date, &[el("db", Genre::Postgres, f)])
            .await
            .unwrap();
        assert_eq!(r3.taille_envoyee, 0);
        assert_eq!(r3.blocs_nouveaux, 0);
        assert_ne!(r3.id, r2.id);
        let ms = d.instantanes(Some("pg")).await.unwrap();
        assert_eq!(ms.len(), 3);
        let session = d.session().await.unwrap();
        assert!(matches!(
            session.sceller("pg", date, vec![]).await,
            Err(ErreurDepot::Invalide(_))
        ));
        assert!(matches!(
            session.sceller("../x", date, vec![]).await,
            Err(ErreurDepot::Invalide(_))
        ));
    }

    #[tokio::test]
    async fn cle_incorrecte_refusee() {
        let (s, d) = depot(3).await;
        assert_eq!(d.initialiser().await.unwrap(), Initialisation::Existant);
        let autre = Depot::new(s.clone(), "quai/vps1", cle(4)).unwrap();
        assert!(matches!(
            autre.initialiser().await,
            Err(ErreurDepot::CleIncorrecte)
        ));
        assert!(matches!(
            autre.session().await,
            Err(ErreurDepot::CleIncorrecte)
        ));
        let vierge = Depot::new(s.clone(), "ailleurs", cle(3)).unwrap();
        assert!(matches!(
            vierge.session().await,
            Err(ErreurDepot::NonInitialise)
        ));
        let dossier = tempfile::tempdir().unwrap();
        let f = ecrire(dossier.path(), "x", b"donnees");
        let r = d
            .ecrire_instantane("etat", Utc::now(), &[el("quai.db", Genre::Etat, f)])
            .await
            .unwrap();
        assert!(matches!(
            autre.manifeste("etat", &r.id).await,
            Err(ErreurDepot::Corrompu(_))
        ));
        assert!(Depot::new(s.clone(), "a/../b", cle(3)).is_err());
        assert_ne!(empreinte_cle(&[3; 32]), empreinte_cle(&[4; 32]));
        assert_eq!(empreinte_cle(&[3; 32]).len(), 16);
        let k = generer_cle();
        assert_ne!(*k, *generer_cle());
    }

    #[tokio::test]
    async fn bloc_altere_detecte() {
        let (s, d) = depot(5).await;
        let dossier = tempfile::tempdir().unwrap();
        let donnees = pseudo_aleatoire(9, 2 * 1024 * 1024);
        let f = ecrire(dossier.path(), "v.tar", &donnees);
        let r = d
            .ecrire_instantane("vol", Utc::now(), &[el("v", Genre::Volume, f)])
            .await
            .unwrap();
        let m = d.manifeste("vol", &r.id).await.unwrap();
        let id = m.elements[0].blocs[1].clone();
        let cle_bloc = format!("quai/vps1/blocs/{}/{id}", &id[..2]);
        let mut o = s.objets()[&cle_bloc].clone();
        let milieu = o.len() / 2;
        o[milieu] ^= 0x40;
        s.remplacer(&cle_bloc, o);
        assert!(d.verifier_leger("vol", &r.id).await.unwrap().intacte());
        let v = d.verifier_complet("vol", &r.id).await.unwrap();
        assert_eq!(v.alteres, vec![id.clone()]);
        let sortie = dossier.path().join("sortie");
        assert!(matches!(
            d.restaurer("vol", &r.id, "v", &sortie).await,
            Err(ErreurDepot::Corrompu(_))
        ));
        assert!(!sortie.exists());
        let autre = m.elements[0].blocs[0].clone();
        let copie = s.objets()[&format!("quai/vps1/blocs/{}/{autre}", &autre[..2])].clone();
        s.remplacer(&cle_bloc, copie);
        assert_eq!(
            d.verifier_complet("vol", &r.id).await.unwrap().alteres,
            vec![id.clone()]
        );
        let st: Arc<dyn Stockage> = s.clone();
        st.supprimer(&cle_bloc).await.unwrap();
        let v = d.verifier_leger("vol", &r.id).await.unwrap();
        assert_eq!(v.manquants, vec![id.clone()]);
        assert_eq!(
            d.verifier_complet("vol", &r.id).await.unwrap().manquants,
            vec![id]
        );
        let mkey = format!("quai/vps1/instantanes/vol/{}", r.id);
        let mut mo = s.objets()[&mkey].clone();
        let n = mo.len() - 1;
        mo[n] ^= 1;
        s.remplacer(&mkey, mo);
        assert!(matches!(
            d.manifeste("vol", &r.id).await,
            Err(ErreurDepot::Corrompu(_))
        ));
    }

    #[tokio::test]
    async fn ramasse_miettes_apres_suppression() {
        let (s, d) = depot(6).await;
        let dossier = tempfile::tempdir().unwrap();
        let commun = pseudo_aleatoire(1, 2 * 1024 * 1024);
        let propre = pseudo_aleatoire(2, 2 * 1024 * 1024);
        let a = ecrire(dossier.path(), "a", &commun);
        let b = ecrire(dossier.path(), "b", &[commun.clone(), propre].concat());
        let r1 = d
            .ecrire_instantane("x", Utc::now(), &[el("a", Genre::Volume, a)])
            .await
            .unwrap();
        let r2 = d
            .ecrire_instantane("y", Utc::now(), &[el("b", Genre::Volume, b)])
            .await
            .unwrap();
        assert_eq!(d.ramasser().await.unwrap(), Liberation::default());
        let blocs =
            |s: &StockageMemoire| s.objets().keys().filter(|k| k.contains("/blocs/")).count();
        let avant = blocs(&s);
        d.supprimer_instantane("y", &r2.id).await.unwrap();
        assert!(matches!(
            d.manifeste("y", &r2.id).await,
            Err(ErreurDepot::Introuvable(_))
        ));
        let l = d.ramasser().await.unwrap();
        assert!(l.blocs >= 1 && l.taille > 1024 * 1024, "{l:?}");
        assert_eq!(blocs(&s), avant - l.blocs as usize);
        assert!(d.verifier_complet("x", &r1.id).await.unwrap().intacte());
        d.supprimer_instantane("x", &r1.id).await.unwrap();
        d.ramasser().await.unwrap();
        assert_eq!(blocs(&s), 0);
        assert!(s.objets().contains_key("quai/vps1/config"));
    }

    #[tokio::test]
    async fn sur_faux_s3() {
        use crate::sauvegarde::stockage::{StockageS3, tests as s3};
        let (url, _) = s3::faux_s3().await;
        let st = Arc::new(
            StockageS3::sans_tls(s3::config(
                &url,
                "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
                "seau",
            ))
            .unwrap(),
        );
        let d = Depot::new(st, "quai", cle(8)).unwrap();
        assert_eq!(d.initialiser().await.unwrap(), Initialisation::Cree);
        let dossier = tempfile::tempdir().unwrap();
        let donnees = pseudo_aleatoire(3, 3 * 1024 * 1024);
        let f = ecrire(dossier.path(), "f", &donnees);
        let r = d
            .ecrire_instantane("pg", Utc::now(), &[el("db", Genre::Postgres, f)])
            .await
            .unwrap();
        let sortie = dossier.path().join("r");
        d.restaurer("pg", &r.id, "db", &sortie).await.unwrap();
        assert!(std::fs::read(&sortie).unwrap() == donnees);
        assert_eq!(d.instantanes(None).await.unwrap().len(), 1);
    }
}
