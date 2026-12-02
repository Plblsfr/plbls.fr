use serde_json::{Value, json};

use super::{Ajouts, Service, labels_service, nom_conteneur};
use crate::moteur::{Conteneur, ErreurMoteur, Identifiants, Labels, Moteur, Resultat, labels_quai};

pub async fn conteneurs_du_service(m: &dyn Moteur, nom: &str) -> Resultat<Vec<Conteneur>> {
    Ok(m.conteneurs()
        .await?
        .into_iter()
        .filter(|c| c.gere() && c.service() == Some(nom))
        .collect())
}

pub async fn preparer(
    m: &dyn Moteur,
    s: &Service,
    auth: Option<&Identifiants>,
) -> Resultat<Vec<String>> {
    let d = &s.definition;
    let mut faits = vec![];
    let reference = d.reference();
    if !m
        .images()
        .await?
        .iter()
        .any(|i| i.tags.contains(&reference))
    {
        m.tirer(&d.image, &d.tag, auth).await?;
        faits.push(format!("image {reference} tirée"));
    }
    faits.extend(preparer_ressources(m, s).await?);
    Ok(faits)
}

pub async fn preparer_ressources(m: &dyn Moteur, s: &Service) -> Resultat<Vec<String>> {
    let d = &s.definition;
    let mut faits = vec![];
    let reseaux = m.reseaux().await?;
    for r in &d.reseaux {
        if !reseaux.iter().any(|x| &x.nom == r) {
            m.creer_reseau(r, false, &labels_quai()).await?;
            faits.push(format!("réseau {r} créé"));
        }
    }
    let volumes = m.volumes().await?;
    for v in d.volumes.iter().filter(|v| v.nomme()) {
        if !volumes.iter().any(|x| x.nom == v.source) {
            let mut l: Labels = labels_quai();
            l.insert(crate::moteur::LABEL_SERVICE.into(), s.nom.clone());
            m.creer_volume(&v.source, &l).await?;
            faits.push(format!("volume {} créé", v.source));
        }
    }
    Ok(faits)
}

pub async fn demarrer(
    m: &dyn Moteur,
    s: &Service,
    ajouts: &Ajouts,
    auth: Option<&Identifiants>,
) -> Resultat<Value> {
    let existants = conteneurs_du_service(m, &s.nom).await?;
    if existants.is_empty() {
        let faits = preparer(m, s, auth).await?;
        let nom = nom_conteneur(&s.nom);
        let spec = s.spec(&nom, ajouts).map_err(ErreurMoteur::Invalide)?;
        let id = m.creer(&spec).await?;
        m.demarrer(&id).await?;
        return Ok(json!({ "created": [nom], "started": [nom], "prepared": faits }));
    }
    let mut demarres = vec![];
    for c in existants.iter().filter(|c| !c.etat.tourne()) {
        m.demarrer(&c.id).await?;
        demarres.push(c.nom.clone());
    }
    Ok(json!({ "created": [], "started": demarres, "prepared": [] }))
}

pub async fn arreter(m: &dyn Moteur, s: &Service) -> Resultat<Value> {
    let mut arretes = vec![];
    for c in conteneurs_du_service(m, &s.nom)
        .await?
        .iter()
        .filter(|c| c.etat.tourne())
    {
        m.arreter(&c.id, s.definition.delai_arret()).await?;
        arretes.push(c.nom.clone());
    }
    Ok(json!({ "stopped": arretes }))
}

pub async fn redemarrer(
    m: &dyn Moteur,
    s: &Service,
    ajouts: &Ajouts,
    auth: Option<&Identifiants>,
) -> Resultat<Value> {
    let existants = conteneurs_du_service(m, &s.nom).await?;
    if existants.is_empty() {
        return demarrer(m, s, ajouts, auth).await;
    }
    let mut faits = vec![];
    for c in &existants {
        if c.etat.tourne() {
            m.redemarrer(&c.id, s.definition.delai_arret()).await?;
        } else {
            m.demarrer(&c.id).await?;
        }
        faits.push(c.nom.clone());
    }
    Ok(json!({ "restarted": faits }))
}

pub async fn retirer_conteneurs(m: &dyn Moteur, nom: &str) -> Resultat<Vec<String>> {
    let mut retires = vec![];
    for c in conteneurs_du_service(m, nom).await? {
        m.supprimer(&c.id, false).await?;
        retires.push(c.nom);
    }
    Ok(retires)
}

pub fn a_jour(s: &Service, c: &Conteneur, coffre: Option<&str>) -> bool {
    labels_service(&s.nom, &s.definition, coffre).get(crate::moteur::LABEL_EMPREINTE)
        == c.labels.get(crate::moteur::LABEL_EMPREINTE)
}
