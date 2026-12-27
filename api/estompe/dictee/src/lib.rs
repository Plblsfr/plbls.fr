use std::ffi::CStr;

pub mod moteur;
#[cfg(feature = "serveur")]
pub mod serveur;
pub mod session;

pub const TAUX: usize = 16_000;
pub const LANGUE: &CStr = c"fr-FR";

pub fn echantillons(octets: &[u8]) -> Vec<f32> {
    octets
        .as_chunks::<2>()
        .0
        .iter()
        .map(|o| f32::from(i16::from_le_bytes(*o)) / 32768.0)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::echantillons;

    #[test]
    fn son_16_bits_en_flottants() {
        assert_eq!(echantillons(&[0, 0, 0, 0x80, 0, 0x40, 9]), [0.0, -1.0, 0.5]);
    }
}
