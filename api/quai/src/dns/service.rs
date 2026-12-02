use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{
    Enregistrement, FournisseurDns, Genre, MARQUEUR, Nouveau, Zone,
    depot::{self, GenreGere, Gere},
    exiger,
    ip::IpPublique,
    normaliser, zone_de,
};
use crate::{etat::AppState, garde::Personne, http::Erreur, journal};

pub const TTL_AUTO: u32 = 1;
pub const TTL_DEFI: u32 = 60;
pub const HTTP01: &str = "http-01";
pub const DNS01: &str = "dns-01";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CorpsDns {
    pub proxied: bool,
    #[serde(default)]
    pub confirm: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Create,
    Update,
    Delete,
    Unchanged,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Etape {
    pub action: Action,
    #[serde(rename = "type")]
    pub genre: Genre,
    pub content: String,
    pub record_id: Option<String>,
    pub unmanaged: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Avertissement {
    pub code: &'static str,
    pub message: String,
}

fn avertir(code: &'static str, message: impl Into<String>) -> Avertissement {
    Avertissement {
        code,
        message: message.into(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Calcul {
    pub etapes: Vec<Etape>,
    pub avertissements: Vec<Avertissement>,
    pub certificat: &'static str,
}

impl Calcul {
    pub fn confirmation_requise(&self) -> bool {
        self.etapes
            .iter()
            .any(|e| e.unmanaged && matches!(e.action, Action::Update | Action::Delete))
    }
}

fn adresse(
    genre: Genre,
    voulu: Option<String>,
    existants: &[&Enregistrement],
    geres: &HashSet<String>,
    proxied: bool,
    etapes: &mut Vec<Etape>,
) {
    let Some(ip) = voulu else {
        return;
    };
    let garde = existants
        .iter()
        .position(|e| e.contenu == ip)
        .or((!existants.is_empty()).then_some(0));
    for (i, e) in existants.iter().enumerate() {
        let unmanaged = !geres.contains(&e.id);
        if Some(i) == garde {
            let action = if e.contenu == ip && e.proxied.unwrap_or(false) == proxied {
                Action::Unchanged
            } else {
                Action::Update
            };
            etapes.push(Etape {
                action,
                genre: genre.clone(),
                content: ip.clone(),
                record_id: Some(e.id.clone()),
                unmanaged,
            });
        } else {
            etapes.push(Etape {
                action: Action::Delete,
                genre: genre.clone(),
                content: e.contenu.clone(),
                record_id: Some(e.id.clone()),
                unmanaged,
            });
        }
    }
    if garde.is_none() {
        etapes.push(Etape {
            action: Action::Create,
            genre,
            content: ip,
            record_id: None,
            unmanaged: false,
        });
    }
}

pub fn calculer(
    ip: &IpPublique,
    existants: &[Enregistrement],
    geres: &HashSet<String>,
    proxied: bool,
) -> Calcul {
    let mut etapes = vec![];
    let mut avertissements = vec![];
    let de =
        |g: Genre| -> Vec<&Enregistrement> { existants.iter().filter(|e| e.genre == g).collect() };
    if ip.v4.is_none() && ip.v6.is_none() {
        avertissements.push(avertir(
            "no_ip",
            "IP publique du serveur inconnue (ni QUAI_PUBLIC_IPV4 ni QUAI_PUBLIC_IPV6, détection en échec) : rien à créer",
        ));
    } else {
        for e in de(Genre::Cname) {
            etapes.push(Etape {
                action: Action::Delete,
                genre: Genre::Cname,
                content: e.contenu.clone(),
                record_id: Some(e.id.clone()),
                unmanaged: !geres.contains(&e.id),
            });
        }
        adresse(
            Genre::A,
            ip.v4.map(|i| i.to_string()),
            &de(Genre::A),
            geres,
            proxied,
            &mut etapes,
        );
        adresse(
            Genre::Aaaa,
            ip.v6.map(|i| i.to_string()),
            &de(Genre::Aaaa),
            geres,
            proxied,
            &mut etapes,
        );
        if ip.v6.is_none() {
            avertissements.push(avertir(
                "no_ipv6",
                "pas d'IPv6 connue : seul un enregistrement A est posé",
            ));
        }
    }
    let gere_apres = !etapes.is_empty();
    let certificat = if proxied && gere_apres { DNS01 } else { HTTP01 };
    if proxied && certificat == HTTP01 {
        avertissements.push(avertir(
            "proxied_http01",
            "proxied sans enregistrement géré par Quai : le certificat serait demandé en HTTP-01, à travers le proxy de Cloudflare",
        ));
    }
    let mut c = Calcul {
        etapes,
        avertissements,
        certificat,
    };
    if c.confirmation_requise() {
        c.avertissements.push(avertir(
            "unmanaged",
            "des enregistrements non créés par Quai seraient modifiés ou supprimés : confirmation requise",
        ));
    }
    c
}

pub struct Contexte {
    pub fournisseur: std::sync::Arc<dyn FournisseurDns>,
    pub domaine: String,
    pub zone: Zone,
    pub enregistrements: Vec<Enregistrement>,
    pub geres: Vec<Gere>,
}

impl Contexte {
    fn ids_geres(&self) -> HashSet<String> {
        self.geres
            .iter()
            .map(|g| g.enregistrement_id.clone())
            .collect()
    }

    fn au_nom(&self) -> Vec<Enregistrement> {
        self.enregistrements
            .iter()
            .filter(|e| {
                e.nom == self.domaine && matches!(e.genre, Genre::A | Genre::Aaaa | Genre::Cname)
            })
            .cloned()
            .collect()
    }

    fn proxied_gere(&self) -> Option<bool> {
        let domaine: Vec<&Gere> = self
            .geres
            .iter()
            .filter(|g| g.genre == GenreGere::Domaine)
            .collect();
        (!domaine.is_empty()).then(|| domaine.iter().any(|g| g.proxied))
    }
}

pub async fn contexte(state: &AppState, domaine: &str) -> Result<Contexte, Erreur> {
    let domaine = normaliser(domaine)?;
    let fournisseur = exiger(state).await?;
    let zones = fournisseur.zones().await?;
    let zone = zone_de(&zones, &domaine).cloned().ok_or_else(|| {
        Erreur::introuvable(format!(
            "aucune zone du compte Cloudflare ne couvre {domaine}"
        ))
    })?;
    let enregistrements = fournisseur.enregistrements(&zone.id).await?;
    let geres = depot::par_nom(state.base(), &domaine)
        .await?
        .into_iter()
        .filter(|g| g.zone_id == zone.id)
        .collect();
    Ok(Contexte {
        fournisseur,
        domaine,
        zone,
        enregistrements,
        geres,
    })
}

pub fn zone_introuvable(e: Erreur) -> Erreur {
    if e.code == "not_found" {
        Erreur::new(e.statut, "zone_not_found", e.message)
    } else {
        e
    }
}

pub async fn services_par_domaine(
    state: &AppState,
) -> Result<BTreeMap<String, BTreeSet<String>>, Erreur> {
    let mut m: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for r in crate::proxy::route::lister(state.base()).await? {
        m.entry(r.definition.domaine)
            .or_default()
            .insert(r.definition.service);
    }
    Ok(m)
}

pub fn vue_enregistrement(
    e: &Enregistrement,
    geres: &HashMap<String, GenreGere>,
    services: &BTreeMap<String, BTreeSet<String>>,
) -> Value {
    let genre = geres.get(&e.id);
    json!({
        "id": e.id,
        "type": e.genre.texte(),
        "name": e.nom,
        "content": e.contenu,
        "proxied": e.proxied,
        "ttl": e.ttl,
        "comment": e.commentaire,
        "managed": genre.is_some(),
        "kind": genre.map(|g| g.vue()),
        "services": services.get(&e.nom).cloned().unwrap_or_default(),
    })
}

pub fn trier(v: &mut [Enregistrement]) {
    v.sort_by(|a, b| {
        (a.nom.as_str(), a.genre.texte(), a.contenu.as_str()).cmp(&(
            b.nom.as_str(),
            b.genre.texte(),
            b.contenu.as_str(),
        ))
    });
}

fn index(geres: &[Gere]) -> HashMap<String, GenreGere> {
    geres
        .iter()
        .map(|g| (g.enregistrement_id.clone(), g.genre))
        .collect()
}

async fn vues(
    state: &AppState,
    mut au_nom: Vec<Enregistrement>,
    geres: &[Gere],
) -> Result<Vec<Value>, Erreur> {
    trier(&mut au_nom);
    let services = services_par_domaine(state).await?;
    let idx = index(geres);
    Ok(au_nom
        .iter()
        .map(|e| vue_enregistrement(e, &idx, &services))
        .collect())
}

pub async fn plan(state: &AppState, domaine: &str, proxied: Option<bool>) -> Result<Value, Erreur> {
    let c = contexte(state, domaine).await.map_err(zone_introuvable)?;
    let proxied_gere = c.proxied_gere();
    let voulu = proxied.or(proxied_gere).unwrap_or(false);
    let ip = state.ip_publique().await;
    let au_nom = c.au_nom();
    let calcul = calculer(&ip, &au_nom, &c.ids_geres(), voulu);
    Ok(json!({
        "domain": c.domaine,
        "zone": c.zone,
        "records": vues(state, au_nom, &c.geres).await?,
        "managed": proxied_gere.is_some(),
        "proxied": proxied_gere,
        "plan": calcul.etapes,
        "needs_confirm": calcul.confirmation_requise(),
        "warnings": calcul.avertissements,
        "certificate": calcul.certificat,
    }))
}

#[derive(Clone, Debug)]
pub struct Application {
    pub domaine: String,
    pub resultat: &'static str,
    pub enregistrements: Vec<Value>,
    pub avertissements: Vec<Avertissement>,
}

impl Application {
    pub fn vue(&self) -> Value {
        json!({
            "domain": self.domaine,
            "result": self.resultat,
            "records": self.enregistrements,
            "warnings": self.avertissements,
        })
    }
}

async fn executer(
    state: &AppState,
    c: &Contexte,
    calcul: &Calcul,
    proxied: bool,
) -> Result<&'static str, Erreur> {
    let f = c.fournisseur.as_ref();
    let base = state.base();
    let mut ordre: Vec<&Etape> = calcul.etapes.iter().collect();
    ordre.sort_by_key(|e| match e.action {
        Action::Delete => 0,
        Action::Update => 1,
        Action::Create => 2,
        Action::Unchanged => 3,
    });
    let nouveau = |e: &Etape| Nouveau {
        genre: e.genre.clone(),
        nom: c.domaine.clone(),
        contenu: e.content.clone(),
        proxied: Some(proxied),
        ttl: TTL_AUTO,
        commentaire: Some(MARQUEUR.to_string()),
    };
    for e in ordre {
        let id = e.record_id.clone().unwrap_or_default();
        match e.action {
            Action::Delete => {
                f.supprimer(&c.zone.id, &id).await?;
                depot::oublier(base, &c.zone.id, &id).await?;
            }
            Action::Update => {
                let r = f.modifier(&c.zone.id, &id, &nouveau(e)).await?;
                depot::marquer(base, &c.zone.id, &r, GenreGere::Domaine, proxied).await?;
            }
            Action::Create => {
                let r = f.creer(&c.zone.id, &nouveau(e)).await?;
                depot::marquer(base, &c.zone.id, &r, GenreGere::Domaine, proxied).await?;
            }
            Action::Unchanged => {}
        }
        if e.action != Action::Unchanged {
            tracing::info!(
                "DNS : {:?} {} {} ({})",
                e.action,
                e.genre.texte(),
                c.domaine,
                c.zone.nom
            );
        }
    }
    let a = |x: Action| calcul.etapes.iter().any(|e| e.action == x);
    Ok(if a(Action::Create) {
        "created"
    } else if a(Action::Update) || a(Action::Delete) {
        "updated"
    } else {
        "unchanged"
    })
}

fn actions(calcul: &Calcul) -> Value {
    json!(
        calcul
            .etapes
            .iter()
            .filter(|e| e.action != Action::Unchanged)
            .map(|e| json!({"action": e.action, "type": e.genre.texte(), "unmanaged": e.unmanaged}))
            .collect::<Vec<_>>()
    )
}

pub async fn appliquer(
    state: &AppState,
    p: &Personne,
    domaine: &str,
    corps: CorpsDns,
) -> (Result<Application, Erreur>, Vec<Avertissement>) {
    let mut avertissements = vec![];
    let mut faites = json!([]);
    let r = async {
        let c = contexte(state, domaine).await.map_err(zone_introuvable)?;
        let ip = state.ip_publique().await;
        let calcul = calculer(&ip, &c.au_nom(), &c.ids_geres(), corps.proxied);
        avertissements = calcul.avertissements.clone();
        faites = actions(&calcul);
        if calcul.confirmation_requise() && !corps.confirm {
            return Err(Erreur::conflit(
                "dns_record_unmanaged",
                format!(
                    "{} : des enregistrements non créés par Quai seraient modifiés ou supprimés ; confirmer pour continuer",
                    c.domaine
                ),
            ));
        }
        let resultat = executer(state, &c, &calcul, corps.proxied).await?;
        let mut apres: Vec<Enregistrement> = c
            .fournisseur
            .enregistrements(&c.zone.id)
            .await?
            .into_iter()
            .filter(|e| e.nom == c.domaine && matches!(e.genre, Genre::A | Genre::Aaaa | Genre::Cname))
            .collect();
        trier(&mut apres);
        let geres = depot::par_nom(state.base(), &c.domaine).await?;
        Ok(Application {
            enregistrements: vues(state, apres, &geres).await?,
            domaine: c.domaine,
            resultat,
            avertissements: calcul.avertissements,
        })
    }
    .await;
    let cible = format!(
        "dns:{}",
        normaliser(domaine).unwrap_or_else(|_| domaine.to_string())
    );
    journal::noter(
        state.base(),
        p,
        "dns.upsert",
        &cible,
        json!({"proxied": corps.proxied, "actions": faites}),
        &r,
    )
    .await;
    (r, avertissements)
}

pub async fn retirer(state: &AppState, p: &Personne, domaine: &str) -> Result<(), Erreur> {
    let r = async {
        let domaine = normaliser(domaine)?;
        let geres: Vec<Gere> = depot::par_nom(state.base(), &domaine)
            .await?
            .into_iter()
            .filter(|g| g.genre == GenreGere::Domaine)
            .collect();
        if geres.is_empty() {
            return Err(Erreur::introuvable(format!(
                "aucun enregistrement géré par Quai pour {domaine}"
            )));
        }
        let f = exiger(state).await?;
        let mut presents: HashMap<String, HashSet<String>> = HashMap::new();
        for g in &geres {
            if !presents.contains_key(&g.zone_id) {
                let ids = f
                    .enregistrements(&g.zone_id)
                    .await?
                    .into_iter()
                    .map(|e| e.id)
                    .collect();
                presents.insert(g.zone_id.clone(), ids);
            }
            if presents[&g.zone_id].contains(&g.enregistrement_id) {
                f.supprimer(&g.zone_id, &g.enregistrement_id).await?;
            }
            depot::oublier(state.base(), &g.zone_id, &g.enregistrement_id).await?;
            tracing::info!("DNS : {} {} supprimé", g.type_dns, g.nom);
        }
        Ok(geres.len())
    }
    .await;
    let n = r.as_ref().map(|n| *n).unwrap_or_default();
    journal::noter(
        state.base(),
        p,
        "dns.delete",
        &format!(
            "dns:{}",
            normaliser(domaine).unwrap_or_else(|_| domaine.to_string())
        ),
        json!({"records": n}),
        &r,
    )
    .await;
    r.map(|_| ())
}
