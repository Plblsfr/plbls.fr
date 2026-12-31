use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};

pub const VIDE: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

fn hex(o: &[u8]) -> String {
    o.iter().map(|b| format!("{b:02x}")).collect()
}

fn mac(cle: &[u8], donnee: &str) -> Vec<u8> {
    let mut m = Hmac::<Sha256>::new_from_slice(cle).expect("clé HMAC");
    m.update(donnee.as_bytes());
    m.finalize().into_bytes().to_vec()
}

pub struct Signature<'a> {
    pub acces: &'a str,
    pub secret: &'a str,
    pub region: &'a str,
    pub horodatage: &'a str,
}

impl Signature<'_> {
    pub fn autorisation(
        &self,
        methode: &str,
        chemin: &str,
        requete: &str,
        entetes: &[(&str, &str)],
        empreinte: &str,
    ) -> String {
        let mut e: Vec<(String, &str)> = entetes
            .iter()
            .map(|(k, v)| (k.to_ascii_lowercase(), v.trim()))
            .collect();
        e.sort();
        let signes = e
            .iter()
            .map(|(k, _)| k.as_str())
            .collect::<Vec<_>>()
            .join(";");
        let canoniques: String = e.iter().map(|(k, v)| format!("{k}:{v}\n")).collect();
        let canonique =
            format!("{methode}\n{chemin}\n{requete}\n{canoniques}\n{signes}\n{empreinte}");
        let jour = &self.horodatage[..8];
        let portee = format!("{jour}/{}/s3/aws4_request", self.region);
        let a_signer = format!(
            "AWS4-HMAC-SHA256\n{}\n{portee}\n{}",
            self.horodatage,
            hex(&Sha256::digest(canonique.as_bytes()))
        );
        let k = mac(format!("AWS4{}", self.secret).as_bytes(), jour);
        let k = mac(&k, self.region);
        let k = mac(&k, "s3");
        let k = mac(&k, "aws4_request");
        format!(
            "AWS4-HMAC-SHA256 Credential={}/{portee}, SignedHeaders={signes}, Signature={}",
            self.acces,
            hex(&mac(&k, &a_signer))
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_de_l_exemple_aws() {
        let s = Signature {
            acces: "AKIAIOSFODNN7EXAMPLE",
            secret: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
            region: "us-east-1",
            horodatage: "20130524T000000Z",
        };
        let a = s.autorisation(
            "GET",
            "/test.txt",
            "",
            &[
                ("Host", "examplebucket.s3.amazonaws.com"),
                ("x-amz-date", "20130524T000000Z"),
                ("Range", "bytes=0-9"),
                ("x-amz-content-sha256", VIDE),
            ],
            VIDE,
        );
        assert_eq!(
            a,
            "AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request, \
             SignedHeaders=host;range;x-amz-content-sha256;x-amz-date, \
             Signature=f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"
        );
    }

    #[test]
    fn signature_d_une_liste_de_l_exemple_aws() {
        let s = Signature {
            acces: "AKIAIOSFODNN7EXAMPLE",
            secret: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
            region: "us-east-1",
            horodatage: "20130524T000000Z",
        };
        let a = s.autorisation(
            "GET",
            "/",
            "max-keys=2&prefix=J",
            &[
                ("Host", "examplebucket.s3.amazonaws.com"),
                ("x-amz-date", "20130524T000000Z"),
                ("x-amz-content-sha256", VIDE),
            ],
            VIDE,
        );
        assert!(a.ends_with("34b48302e7b5fa45bde8084f4b7868a86f0a534bc59db6670ed5711ef69dc6f7"));
    }
}
