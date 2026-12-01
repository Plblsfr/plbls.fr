use aws_lc_rs::{
    aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey},
    hmac,
    rand::{SecureRandom, SystemRandom},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use sqlx::PgPool;

const ETIQUETTE_AEAD: &[u8] = b"tirelire:iban:aead";
const ETIQUETTE_INDEX: &[u8] = b"tirelire:iban:index";
const CONTEXTE: &[u8] = b"comptes.iban";

#[derive(Clone)]
pub struct Cle([u8; 32]);

impl Cle {
    pub fn depuis_base64(texte: &str) -> Result<Self, String> {
        let octets = STANDARD
            .decode(texte.trim())
            .map_err(|_| "TIRELIRE_CHIFFREMENT_CLE : base64 illisible".to_string())?;
        let cle = octets
            .try_into()
            .map_err(|_| "TIRELIRE_CHIFFREMENT_CLE : 32 octets attendus".to_string())?;
        Ok(Self(cle))
    }

    pub fn pour_tests() -> Self {
        Self([7; 32])
    }
}

impl std::fmt::Debug for Cle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Cle(…)")
    }
}

pub struct Coffre {
    aead: LessSafeKey,
    index: hmac::Key,
}

impl Coffre {
    pub fn new(cle: &Cle) -> Self {
        let racine = hmac::Key::new(hmac::HMAC_SHA256, &cle.0);
        let derivee = |etiquette: &[u8]| hmac::sign(&racine, etiquette).as_ref().to_vec();
        let aead = UnboundKey::new(&AES_256_GCM, &derivee(ETIQUETTE_AEAD))
            .expect("clé AES-256 de 32 octets");
        Self {
            aead: LessSafeKey::new(aead),
            index: hmac::Key::new(hmac::HMAC_SHA256, &derivee(ETIQUETTE_INDEX)),
        }
    }

    pub fn chiffrer(&self, iban: &str) -> Vec<u8> {
        let mut nonce = [0u8; NONCE_LEN];
        SystemRandom::new()
            .fill(&mut nonce)
            .expect("aléa système disponible");
        let mut corps = iban.as_bytes().to_vec();
        self.aead
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(CONTEXTE),
                &mut corps,
            )
            .expect("chiffrement AES-GCM");
        let mut sortie = nonce.to_vec();
        sortie.extend(corps);
        sortie
    }

    pub fn ouvrir(&self, octets: &[u8]) -> Result<String, sqlx::Error> {
        let illisible = || sqlx::Error::Decode("IBAN chiffré illisible".into());
        let (nonce, corps) = octets.split_at_checked(NONCE_LEN).ok_or_else(illisible)?;
        let nonce: [u8; NONCE_LEN] = nonce.try_into().map_err(|_| illisible())?;
        let mut tampon = corps.to_vec();
        let clair = self
            .aead
            .open_in_place(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(CONTEXTE),
                &mut tampon,
            )
            .map_err(|_| illisible())?;
        String::from_utf8(clair.to_vec()).map_err(|_| illisible())
    }

    pub fn ouvrir_base64(&self, texte: &str) -> Result<String, sqlx::Error> {
        let octets = STANDARD
            .decode(texte)
            .map_err(|e| sqlx::Error::Decode(e.into()))?;
        self.ouvrir(&octets)
    }

    pub fn empreinte(&self, iban: &str) -> Vec<u8> {
        hmac::sign(&self.index, iban.as_bytes()).as_ref().to_vec()
    }
}

pub fn ouvrir_json(coffre: &Coffre, objet: &mut Value) -> Result<(), sqlx::Error> {
    let chiffre = objet
        .get("chiffre")
        .and_then(Value::as_str)
        .ok_or_else(|| sqlx::Error::Decode("IBAN chiffré absent".into()))?
        .to_string();
    let iban = coffre.ouvrir_base64(&chiffre)?;
    if let Some(o) = objet.as_object_mut() {
        o.remove("chiffre");
        o.insert("iban".into(), json!(iban));
    }
    Ok(())
}

pub async fn migrer(pool: &PgPool, coffre: &Coffre) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("LOCK TABLE comptes IN SHARE ROW EXCLUSIVE MODE")
        .execute(&mut *tx)
        .await?;
    let en_clair: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM information_schema.columns
         WHERE table_schema = current_schema() AND table_name = 'comptes' AND column_name = 'iban')",
    )
    .fetch_one(&mut *tx)
    .await?;
    if !en_clair {
        return tx.commit().await;
    }
    let a_chiffrer: Vec<(i64, String)> =
        sqlx::query_as("SELECT id, iban FROM comptes WHERE iban_chiffre IS NULL")
            .fetch_all(&mut *tx)
            .await?;
    for (id, iban) in a_chiffrer {
        sqlx::query("UPDATE comptes SET iban_chiffre = $2, iban_empreinte = $3 WHERE id = $1")
            .bind(id)
            .bind(coffre.chiffrer(&iban))
            .bind(coffre.empreinte(&iban))
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query(
        "ALTER TABLE comptes DROP CONSTRAINT IF EXISTS comptes_sub_iban_key,
         DROP COLUMN iban,
         ALTER COLUMN iban_chiffre SET NOT NULL,
         ALTER COLUMN iban_empreinte SET NOT NULL,
         ADD CONSTRAINT comptes_sub_empreinte_key UNIQUE (sub, iban_empreinte)",
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coffre() -> Coffre {
        Coffre::new(&Cle::pour_tests())
    }

    #[test]
    fn aller_retour() {
        let c = coffre();
        let chiffre = c.chiffrer("FR7612345678900199998888777");
        assert_ne!(chiffre, b"FR7612345678900199998888777".to_vec());
        assert_eq!(c.ouvrir(&chiffre).unwrap(), "FR7612345678900199998888777");
    }

    #[test]
    fn nonce_aleatoire() {
        let c = coffre();
        assert_ne!(c.chiffrer("FR76000"), c.chiffrer("FR76000"));
    }

    #[test]
    fn altere_refuse() {
        let c = coffre();
        let mut chiffre = c.chiffrer("FR76000");
        let n = chiffre.len() - 1;
        chiffre[n] ^= 1;
        assert!(c.ouvrir(&chiffre).is_err());
        assert!(c.ouvrir(&[0; 4]).is_err());
    }

    #[test]
    fn autre_cle_refusee() {
        let autre = Coffre::new(&Cle([9; 32]));
        assert!(autre.ouvrir(&coffre().chiffrer("FR76000")).is_err());
    }

    #[test]
    fn empreinte_stable_et_distincte() {
        let c = coffre();
        assert_eq!(c.empreinte("FR76000"), c.empreinte("FR76000"));
        assert_ne!(c.empreinte("FR76000"), c.empreinte("FR76001"));
        assert_ne!(c.empreinte("FR76000"), autre_index());
    }

    fn autre_index() -> Vec<u8> {
        Coffre::new(&Cle([9; 32])).empreinte("FR76000")
    }

    #[test]
    fn cle_base64() {
        assert!(Cle::depuis_base64("pas du base64 !").is_err());
        assert!(Cle::depuis_base64(&STANDARD.encode([1u8; 16])).is_err());
        assert!(Cle::depuis_base64(&STANDARD.encode([1u8; 32])).is_ok());
    }

    #[test]
    fn cle_debug_masquee() {
        assert_eq!(format!("{:?}", Cle::pour_tests()), "Cle(…)");
    }

    #[tokio::test]
    async fn migrer_chiffre_les_comptes_existants() {
        let Some((_base, url)) = crate::testutil::postgres().await else {
            return;
        };
        let pool = PgPool::connect(&url).await.unwrap();
        crate::MIGRATIONS.run(&pool).await.unwrap();
        sqlx::query("INSERT INTO personnes (sub) VALUES ('alice')")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO comptes (sub, banque, iban) VALUES ('alice', 'cmb', 'FR7612345678900123456789034')",
        )
        .execute(&pool)
        .await
        .unwrap();
        let c = coffre();
        migrer(&pool, &c).await.unwrap();
        migrer(&pool, &c).await.unwrap();
        let (chiffre, empreinte): (Vec<u8>, Vec<u8>) =
            sqlx::query_as("SELECT iban_chiffre, iban_empreinte FROM comptes")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(c.ouvrir(&chiffre).unwrap(), "FR7612345678900123456789034");
        assert_eq!(empreinte, c.empreinte("FR7612345678900123456789034"));
        let en_clair: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM information_schema.columns WHERE table_name = 'comptes' AND column_name = 'iban'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(en_clair, 0);
    }
}
