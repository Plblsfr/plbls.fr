use std::os::{
    linux::net::SocketAddrExt,
    unix::net::{SocketAddr, UnixDatagram},
};

fn adresse(chemin: &str) -> std::io::Result<SocketAddr> {
    match chemin.strip_prefix('@') {
        Some(nom) => SocketAddr::from_abstract_name(nom.as_bytes()),
        None => SocketAddr::from_pathname(chemin),
    }
}

pub fn envoyer(socket: Option<&str>, message: &str) -> std::io::Result<bool> {
    let Some(chemin) = socket.filter(|s| !s.is_empty()) else {
        return Ok(false);
    };
    let s = UnixDatagram::unbound()?;
    s.send_to_addr(message.as_bytes(), &adresse(chemin)?)?;
    Ok(true)
}

pub fn notifier(message: &str) {
    if let Err(e) = envoyer(std::env::var("NOTIFY_SOCKET").ok().as_deref(), message) {
        tracing::warn!("notification systemd {message} non envoyée : {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notification_sur_une_socket_de_fichier_et_abstraite() {
        assert!(!envoyer(None, "READY=1").unwrap());
        assert!(!envoyer(Some(""), "READY=1").unwrap());
        let d = tempfile::tempdir().unwrap();
        let chemin = d.path().join("notify.sock");
        let r = UnixDatagram::bind(&chemin).unwrap();
        assert!(envoyer(chemin.to_str(), "READY=1").unwrap());
        let mut tampon = [0u8; 32];
        let n = r.recv(&mut tampon).unwrap();
        assert_eq!(&tampon[..n], b"READY=1");
        let nom = format!("quai-test-{}", std::process::id());
        let r = UnixDatagram::bind_addr(&SocketAddr::from_abstract_name(nom.as_bytes()).unwrap())
            .unwrap();
        assert!(envoyer(Some(&format!("@{nom}")), "STATUS=essai").unwrap());
        let n = r.recv(&mut tampon).unwrap();
        assert_eq!(&tampon[..n], b"STATUS=essai");
        assert!(envoyer(d.path().join("absent.sock").to_str(), "READY=1").is_err());
    }
}
