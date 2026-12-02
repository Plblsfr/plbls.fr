use std::collections::{BTreeMap, HashSet};

use serde::Serialize;

use crate::{
    deploiement,
    etat::AppState,
    http::Erreur,
    moteur::{ErreurMoteur, Image},
    services,
};

pub const GARDER_MAX: usize = 50;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceImage {
    pub nom: String,
    pub image: String,
    pub tag: String,
    pub digests: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Retrait {
    pub id: String,
    pub service: String,
    pub references: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub retraits: Vec<Retrait>,
    pub gardees: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct EchecRetrait {
    pub id: String,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Bilan {
    pub keep: usize,
    pub dry_run: bool,
    pub removed: Vec<Retrait>,
    pub kept: usize,
    pub errors: Vec<EchecRetrait>,
}

pub fn depot_de(reference: &str) -> &str {
    if let Some((d, _)) = reference.split_once('@') {
        return d;
    }
    match reference.rfind(':') {
        Some(i) if !reference[i..].contains('/') => &reference[..i],
        _ => reference,
    }
}

fn recents(digests: &[String], n: usize) -> Vec<&str> {
    let mut vus: Vec<&str> = vec![];
    for d in digests {
        if vus.len() == n {
            break;
        }
        if !vus.contains(&d.as_str()) {
            vus.push(d);
        }
    }
    vus
}

pub fn planifier(
    images: &[Image],
    services: &[ServiceImage],
    conteneurs: &[String],
    garder: usize,
) -> Plan {
    let mut plan = Plan::default();
    for i in images {
        let references: Vec<&String> = i
            .tags
            .iter()
            .chain(&i.digests)
            .filter(|r| !r.starts_with("<none>"))
            .collect();
        let siens: Vec<&ServiceImage> = services
            .iter()
            .filter(|s| references.iter().any(|r| depot_de(r) == s.image))
            .collect();
        let Some(premier) = siens.first() else {
            continue;
        };
        let utilisee = i.conteneurs > 0
            || conteneurs
                .iter()
                .any(|c| *c == i.id || references.contains(&c));
        let courante = siens
            .iter()
            .any(|s| i.tags.contains(&crate::moteur::reference(&s.image, &s.tag)));
        let recente = siens.iter().any(|s| {
            recents(&s.digests, garder)
                .iter()
                .any(|d| i.id == *d || i.digests.contains(&format!("{}@{d}", s.image)))
        });
        if utilisee || courante || recente {
            plan.gardees += 1;
        } else {
            plan.retraits.push(Retrait {
                id: i.id.clone(),
                service: premier.nom.clone(),
                references: references
                    .into_iter()
                    .filter(|r| siens.iter().any(|s| depot_de(r) == s.image))
                    .cloned()
                    .collect(),
            });
        }
    }
    plan
}

async fn retirer(state: &AppState, r: &Retrait) -> Result<bool, String> {
    for reference in &r.references {
        match state.moteur().supprimer_image(reference).await {
            Ok(()) | Err(ErreurMoteur::Introuvable(_)) => {}
            Err(ErreurMoteur::Conflit(_)) => return Ok(false),
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(true)
}

pub async fn nettoyer(
    state: &AppState,
    garder: usize,
    a_blanc: bool,
    seul: Option<&str>,
) -> Result<Bilan, Erreur> {
    let tous = services::depot::lister(state.base()).await?;
    let mut gardes = vec![];
    let mut occupees = HashSet::new();
    let retenus: Vec<&services::Service> = match seul {
        Some(nom) => {
            let image = tous
                .iter()
                .find(|s| s.nom == nom)
                .map(|s| s.definition.image.as_str());
            tous.iter()
                .filter(|s| Some(s.definition.image.as_str()) == image)
                .collect()
        }
        None => {
            for s in &tous {
                match state.verrou(&s.nom).try_lock_owned() {
                    Ok(g) => gardes.push(g),
                    Err(_) => {
                        occupees.insert(s.definition.image.as_str());
                    }
                }
            }
            tous.iter()
                .filter(|s| !occupees.contains(s.definition.image.as_str()))
                .collect()
        }
    };
    let mut digests: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (service, digest) in deploiement::depot::digests_reussis(state.base()).await? {
        digests.entry(service).or_default().push(digest);
    }
    let services: Vec<ServiceImage> = retenus
        .iter()
        .map(|s| ServiceImage {
            nom: s.nom.clone(),
            image: s.definition.image.clone(),
            tag: s.definition.tag.clone(),
            digests: digests.remove(&s.nom).unwrap_or_default(),
        })
        .collect();
    let m = state.moteur();
    let images = m.images().await?;
    let conteneurs: Vec<String> = m.conteneurs().await?.into_iter().map(|c| c.image).collect();
    let plan = planifier(&images, &services, &conteneurs, garder);
    let mut bilan = Bilan {
        keep: garder,
        dry_run: a_blanc,
        removed: vec![],
        kept: plan.gardees,
        errors: vec![],
    };
    if a_blanc {
        bilan.removed = plan.retraits;
        return Ok(bilan);
    }
    for r in plan.retraits {
        match retirer(state, &r).await {
            Ok(true) => bilan.removed.push(r),
            Ok(false) => bilan.kept += 1,
            Err(message) => bilan.errors.push(EchecRetrait { id: r.id, message }),
        }
    }
    drop(gardes);
    Ok(bilan)
}

impl Bilan {
    pub fn resume(&self) -> String {
        let mut texte = format!(
            "{} image(s) supprimée(s), {} gardée(s)",
            self.removed.len(),
            self.kept
        );
        for e in &self.errors {
            texte.push_str(&format!(" ; {} : {}", e.id, e.message));
        }
        texte
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WEB: &str = "ghcr.io/plblsfr/web";

    fn image(n: u32, tags: &[&str], digests: &[&str]) -> Image {
        Image {
            id: format!("sha256:{n:064x}"),
            tags: tags.iter().map(|t| t.to_string()).collect(),
            taille: 1,
            cree: 0,
            conteneurs: -1,
            digests: digests.iter().map(|t| t.to_string()).collect(),
        }
    }

    fn digest(n: u32) -> String {
        format!("sha256:{:064x}", n + 1000)
    }

    fn version(n: u32) -> Image {
        image(
            n,
            &[&format!("{WEB}:1.{n}.0")],
            &[&format!("{WEB}@{}", digest(n))],
        )
    }

    fn web(tag: &str, deployes: &[u32]) -> ServiceImage {
        ServiceImage {
            nom: "web".into(),
            image: WEB.into(),
            tag: tag.into(),
            digests: deployes.iter().map(|n| digest(*n)).collect(),
        }
    }

    fn ids(p: &Plan) -> Vec<String> {
        p.retraits.iter().map(|r| r.id.clone()).collect()
    }

    #[test]
    fn depot_d_une_reference() {
        assert_eq!(depot_de("ghcr.io/plblsfr/web:1.0.0"), WEB);
        assert_eq!(depot_de(&format!("{WEB}@{}", digest(1))), WEB);
        assert_eq!(
            depot_de("registre.plbls.fr:5000/web:1"),
            "registre.plbls.fr:5000/web"
        );
        assert_eq!(
            depot_de("registre.plbls.fr:5000/web"),
            "registre.plbls.fr:5000/web"
        );
        assert_eq!(depot_de("nginx"), "nginx");
    }

    #[test]
    fn garde_les_n_derniers_deploiements_et_le_tag_courant() {
        let images: Vec<Image> = (1..=6).map(version).collect();
        let s = web("1.6.0", &[6, 5, 5, 4, 3, 2, 1]);
        let p = planifier(&images, std::slice::from_ref(&s), &[], 3);
        assert_eq!(
            ids(&p),
            [
                image(1, &[], &[]).id,
                image(2, &[], &[]).id,
                image(3, &[], &[]).id
            ]
        );
        assert_eq!(p.gardees, 3);
        assert_eq!(p.retraits[0].service, "web");
        assert_eq!(
            p.retraits[0].references,
            [format!("{WEB}:1.1.0"), format!("{WEB}@{}", digest(1))]
        );
        let p = planifier(&images, &[web("1.1.0", &[6])], &[], 1);
        assert_eq!(p.gardees, 2);
        assert_eq!(p.retraits.len(), 4);
    }

    #[test]
    fn image_utilisee_ou_hors_service_jamais_retiree() {
        let mut images: Vec<Image> = (1..=3).map(version).collect();
        images.push(image(9, &["postgres:17"], &["postgres@sha256:aa"]));
        images.push(image(10, &["<none>:<none>"], &["<none>@<none>"]));
        let mut en_service = version(4);
        en_service.conteneurs = 1;
        images.push(en_service);
        let conteneurs = vec![
            format!("{WEB}@{}", digest(1)),
            image(2, &[], &[]).id,
            "postgres:17".into(),
        ];
        let p = planifier(&images, &[web("9.9.9", &[])], &conteneurs, 3);
        assert_eq!(ids(&p), [image(3, &[], &[]).id]);
        assert_eq!(p.gardees, 3);
    }

    #[test]
    fn digest_local_sans_depot_et_image_partagee() {
        let images = vec![image(1, &[&format!("{WEB}:1.1.0")], &[]), version(2)];
        let s = ServiceImage {
            digests: vec![image(1, &[], &[]).id],
            ..web("x", &[])
        };
        let p = planifier(&images, &[s], &[], 1);
        assert_eq!(ids(&p), [image(2, &[], &[]).id]);
        let autre = ServiceImage {
            nom: "web-bis".into(),
            ..web("1.2.0", &[])
        };
        let p = planifier(&images, &[web("x", &[]), autre], &[], 1);
        assert_eq!(ids(&p), [image(1, &[], &[]).id]);
        assert_eq!(p.gardees, 1);
    }
}
