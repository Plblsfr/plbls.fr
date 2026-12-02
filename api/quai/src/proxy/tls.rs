use std::{collections::HashMap, sync::Arc};

use arc_swap::ArcSwap;
use chrono::{DateTime, Utc};
use rustls::{
    ServerConfig,
    crypto::ring,
    pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject},
    server::{ClientHello, ResolvesServerCert},
    sign::CertifiedKey,
};

#[derive(Default)]
pub struct Certificats {
    par_domaine: ArcSwap<HashMap<String, Arc<CertifiedKey>>>,
}

impl std::fmt::Debug for Certificats {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut d: Vec<String> = self.par_domaine.load().keys().cloned().collect();
        d.sort();
        write!(f, "Certificats({d:?})")
    }
}

pub struct Paire {
    pub cle: Arc<CertifiedKey>,
    pub expire_le: DateTime<Utc>,
}

pub fn lire_paire(chaine_pem: &str, cle_pem: &str) -> Result<Paire, String> {
    let chaine: Vec<CertificateDer<'static>> =
        CertificateDer::pem_slice_iter(chaine_pem.as_bytes())
            .collect::<Result<_, _>>()
            .map_err(|e| format!("chaîne PEM illisible : {e}"))?;
    let premier = chaine
        .first()
        .ok_or_else(|| "chaîne PEM sans certificat".to_string())?;
    let (_, x509) = x509_parser::parse_x509_certificate(premier.as_ref())
        .map_err(|e| format!("certificat illisible : {e}"))?;
    let expire_le = DateTime::from_timestamp(x509.validity().not_after.timestamp(), 0)
        .ok_or_else(|| "date d'expiration illisible".to_string())?;
    let cle = PrivateKeyDer::from_pem_slice(cle_pem.as_bytes())
        .map_err(|e| format!("clé PEM illisible : {e}"))?;
    let signature =
        ring::sign::any_supported_type(&cle).map_err(|e| format!("clé refusée : {e}"))?;
    Ok(Paire {
        cle: Arc::new(CertifiedKey::new(chaine, signature)),
        expire_le,
    })
}

impl Certificats {
    pub fn installer(&self, domaine: &str, cle: Arc<CertifiedKey>) {
        self.par_domaine.rcu(|m| {
            let mut m = HashMap::clone(m);
            m.insert(domaine.to_ascii_lowercase(), cle.clone());
            m
        });
    }

    pub fn domaines(&self) -> Vec<String> {
        let mut d: Vec<String> = self.par_domaine.load().keys().cloned().collect();
        d.sort();
        d
    }

    pub fn choisir(&self, sni: &str) -> Option<Arc<CertifiedKey>> {
        let sni = sni.trim_end_matches('.').to_ascii_lowercase();
        let m = self.par_domaine.load();
        if let Some(c) = m.get(&sni) {
            return Some(c.clone());
        }
        let (_, parent) = sni.split_once('.')?;
        m.get(&format!("*.{parent}")).cloned()
    }
}

impl ResolvesServerCert for Certificats {
    fn resolve(&self, hello: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
        self.choisir(hello.server_name()?)
    }
}

pub fn config_serveur(certificats: Arc<Certificats>) -> Arc<ServerConfig> {
    let mut c = ServerConfig::builder_with_provider(Arc::new(ring::default_provider()))
        .with_protocol_versions(&[&rustls::version::TLS13, &rustls::version::TLS12])
        .expect("versions TLS prises en charge par ring")
        .with_no_client_auth()
        .with_cert_resolver(certificats);
    c.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    Arc::new(c)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn auto_signe(noms: &[&str]) -> (String, String) {
        let c = rcgen::generate_simple_self_signed(
            noms.iter().map(|n| n.to_string()).collect::<Vec<_>>(),
        )
        .unwrap();
        (c.cert.pem(), c.signing_key.serialize_pem())
    }

    #[test]
    fn selection_par_sni_exact_puis_joker() {
        let c = Certificats::default();
        let (a, ka) = auto_signe(&["a.plbls.fr"]);
        let (j, kj) = auto_signe(&["*.plbls.fr"]);
        let pa = lire_paire(&a, &ka).unwrap();
        assert!(pa.expire_le > Utc::now());
        let pj = lire_paire(&j, &kj).unwrap();
        c.installer("a.plbls.fr", pa.cle.clone());
        c.installer("*.plbls.fr", pj.cle.clone());
        assert!(Arc::ptr_eq(&c.choisir("A.plbls.fr.").unwrap(), &pa.cle));
        assert!(Arc::ptr_eq(&c.choisir("b.plbls.fr").unwrap(), &pj.cle));
        assert!(c.choisir("x.b.plbls.fr").is_none());
        assert!(c.choisir("plbls.fr").is_none());
        assert!(c.choisir("autre.fr").is_none());
        assert_eq!(c.domaines(), ["*.plbls.fr", "a.plbls.fr"]);
    }

    #[test]
    fn paires_refusees() {
        let (a, ka) = auto_signe(&["a.fr"]);
        assert!(lire_paire("", &ka).is_err());
        assert!(lire_paire(&a, "").is_err());
        assert!(lire_paire(&ka, &a).is_err());
    }
}
