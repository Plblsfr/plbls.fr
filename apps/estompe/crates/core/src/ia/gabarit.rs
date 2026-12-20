use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use serde::Serialize;

#[derive(Serialize, Debug, PartialEq)]
pub struct Gabarit {
    pub architecture: String,
    pub contexte_max: Option<u64>,
    pub k_par_jeton: u64,
    pub v_par_jeton: u64,
    pub fenetre: Option<u64>,
    pub part_lue: f64,
    pub part_experts: f64,
    pub experts_actifs: f64,
}

const CHAINE_MAX: u64 = 1 << 20;

fn lire<const N: usize>(f: &mut impl Read) -> Result<[u8; N], String> {
    let mut b = [0; N];
    f.read_exact(&mut b).map_err(|e| format!("en-tête GGUF illisible : {e}"))?;
    Ok(b)
}

fn u32_(f: &mut impl Read) -> Result<u32, String> {
    lire::<4>(f).map(u32::from_le_bytes)
}

fn u64_(f: &mut impl Read) -> Result<u64, String> {
    lire::<8>(f).map(u64::from_le_bytes)
}

fn chaine(f: &mut impl Read) -> Result<String, String> {
    let n = u64_(f)?;
    if n > CHAINE_MAX {
        return Err("en-tête GGUF invalide".into());
    }
    let mut b = vec![0; n as usize];
    f.read_exact(&mut b).map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&b).into_owned())
}

fn passer<F: Read + Seek>(f: &mut F, n: u64) -> Result<(), String> {
    if n < 1 << 16 {
        std::io::copy(&mut f.take(n), &mut std::io::sink()).map_err(|e| e.to_string())?;
    } else {
        f.seek(SeekFrom::Current(i64::try_from(n).map_err(|e| e.to_string())?)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

enum Valeur {
    Entiers(Vec<u64>),
    Texte(String),
    Autre,
}

fn taille_fixe(t: u32) -> Option<u64> {
    match t {
        0 | 1 | 7 => Some(1),
        2 | 3 => Some(2),
        4..=6 => Some(4),
        10..=12 => Some(8),
        _ => None,
    }
}

fn entier(f: &mut impl Read, t: u32) -> Result<Option<u64>, String> {
    Ok(match t {
        0 => Some(lire::<1>(f)?[0] as u64),
        1 => Some(lire::<1>(f)?[0] as i8 as u64),
        2 => Some(u16::from_le_bytes(lire(f)?) as u64),
        3 => Some(i16::from_le_bytes(lire(f)?).max(0) as u64),
        4 => Some(u32_(f)? as u64),
        5 => Some(i32::from_le_bytes(lire(f)?).max(0) as u64),
        10 => Some(u64_(f)?),
        11 => Some(i64::from_le_bytes(lire(f)?).max(0) as u64),
        7 => lire::<1>(f).map(|_| None)?,
        6 => lire::<4>(f).map(|_| None)?,
        12 => lire::<8>(f).map(|_| None)?,
        _ => None,
    })
}

fn valeur<F: Read + Seek>(f: &mut F, t: u32, garder: bool) -> Result<Valeur, String> {
    match t {
        8 => chaine(f).map(Valeur::Texte),
        9 => {
            let te = u32_(f)?;
            let n = u64_(f)?;
            match taille_fixe(te) {
                Some(octets) if !garder || n > 4096 => {
                    passer(f, octets.checked_mul(n).ok_or("en-tête GGUF invalide")?)?;
                    Ok(Valeur::Autre)
                }
                Some(_) => {
                    let mut v = Vec::with_capacity(n as usize);
                    for _ in 0..n {
                        v.extend(entier(f, te)?);
                    }
                    Ok(if v.len() as u64 == n { Valeur::Entiers(v) } else { Valeur::Autre })
                }
                None if te == 8 => {
                    for _ in 0..n {
                        let l = u64_(f)?;
                        passer(f, l.min(CHAINE_MAX))?;
                    }
                    Ok(Valeur::Autre)
                }
                None => Err("en-tête GGUF non pris en charge".into()),
            }
        }
        _ => match taille_fixe(t) {
            Some(_) => Ok(entier(f, t)?.map(|v| Valeur::Entiers(vec![v])).unwrap_or_else(|| Valeur::Autre)),
            None => Err("en-tête GGUF non pris en charge".into()),
        },
    }
}

struct Poids {
    total: u64,
    lus: u64,
    experts: u64,
}

fn poids<F: Read + Seek>(f: &mut F, tenseurs: u64, alignement: u64, actifs: f64) -> Result<Poids, String> {
    let mut liste = Vec::new();
    for _ in 0..tenseurs {
        let nom = chaine(f)?;
        let dims = u32_(f)?;
        passer(f, 8 * dims as u64)?;
        let _type = u32_(f)?;
        liste.push((u64_(f)?, nom));
    }
    let position = f.stream_position().map_err(|e| e.to_string())?;
    let fin = f.seek(SeekFrom::End(0)).map_err(|e| e.to_string())?;
    let donnees = fin.saturating_sub(position.div_ceil(alignement.max(1)) * alignement.max(1));
    liste.sort();
    let sortie = liste.iter().any(|(_, n)| n == "output.weight");
    let mut p = Poids { total: 0, lus: 0, experts: 0 };
    for (i, (debut, nom)) in liste.iter().enumerate() {
        let taille = liste.get(i + 1).map_or(donnees, |(suivant, _)| *suivant).saturating_sub(*debut);
        p.total += taille;
        if nom.contains("_exps") {
            p.experts += taille;
            p.lus += (taille as f64 * actifs) as u64;
        } else if !(nom.starts_with("per_layer_token_embd") || nom.starts_with("token_embd") && sortie) {
            p.lus += taille;
        }
    }
    Ok(p)
}

type Cles = HashMap<String, Vec<u64>>;

fn metadonnees<F: Read + Seek>(f: &mut F) -> Result<(String, Cles, u64), String> {
    if &lire::<4>(f)? != b"GGUF" {
        return Err("ce fichier n'est pas un modèle GGUF".into());
    }
    if u32_(f)? < 2 {
        return Err("version de GGUF trop ancienne".into());
    }
    let tenseurs = u64_(f)?;
    let n = u64_(f)?;
    let (mut arch, mut cles) = (String::new(), HashMap::new());
    for _ in 0..n {
        let cle = chaine(f)?;
        let t = u32_(f)?;
        match valeur(f, t, !cle.starts_with("tokenizer."))? {
            Valeur::Texte(s) if cle == "general.architecture" => arch = s,
            Valeur::Entiers(v) => {
                cles.insert(cle, v);
            }
            _ => {}
        }
    }
    Ok((arch, cles, tenseurs))
}

pub fn depuis<F: Read + Seek>(f: &mut F) -> Result<Gabarit, String> {
    let (arch, cles, tenseurs) = metadonnees(f)?;
    let un = |nom: &str| cles.get(&format!("{arch}.{nom}")).and_then(|v| v.first().copied());
    let couches = un("block_count").ok_or("nombre de couches absent de l'en-tête")?;
    let tetes = un("attention.head_count").unwrap_or(0);
    let tetes_kv: Vec<u64> = match cles.get(&format!("{arch}.attention.head_count_kv")) {
        Some(v) if v.len() as u64 == couches => v.clone(),
        Some(v) => vec![v.first().copied().unwrap_or(tetes); couches as usize],
        None => vec![tetes; couches as usize],
    };
    let dim = un("embedding_length").unwrap_or(0).checked_div(tetes).unwrap_or(0);
    let somme: u64 = tetes_kv.iter().sum();
    let (k, v) = match un("attention.kv_lora_rank") {
        Some(rang) => (couches * (rang + un("rope.dimension_count").unwrap_or(0)), 0),
        None => (somme * un("attention.key_length").unwrap_or(dim), somme * un("attention.value_length").unwrap_or(dim)),
    };
    let (contexte_max, fenetre) = (un("context_length"), un("attention.sliding_window"));
    let experts_actifs = match (un("expert_used_count"), un("expert_count")) {
        (Some(u), Some(n)) if n > 0 => (u as f64 / n as f64).min(1.0),
        _ => 1.0,
    };
    let alignement = cles.get("general.alignment").and_then(|v| v.first().copied()).unwrap_or(32);
    let (part_lue, part_experts) = match poids(f, tenseurs, alignement, experts_actifs) {
        Ok(p) if p.total > 0 => (p.lus as f64 / p.total as f64, p.experts as f64 / p.total as f64),
        _ => (1.0, 0.0),
    };
    Ok(Gabarit { architecture: arch, contexte_max, k_par_jeton: k, v_par_jeton: v, fenetre, part_lue, part_experts, experts_actifs })
}

pub fn lire_fichier(chemin: &Path) -> Result<Gabarit, String> {
    depuis(&mut BufReader::new(File::open(chemin).map_err(|e| e.to_string())?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn s(o: &mut Vec<u8>, t: &str) {
        o.extend((t.len() as u64).to_le_bytes());
        o.extend(t.as_bytes());
    }

    type Ecrire<'a> = &'a dyn Fn(&mut Vec<u8>);

    fn entete(cles: &[(&str, Ecrire)]) -> Vec<u8> {
        let mut o = b"GGUF".to_vec();
        o.extend(3u32.to_le_bytes());
        o.extend(0u64.to_le_bytes());
        o.extend((cles.len() as u64).to_le_bytes());
        for (c, v) in cles {
            s(&mut o, c);
            v(&mut o);
        }
        o
    }

    fn u32v(n: u32) -> impl Fn(&mut Vec<u8>) {
        move |o: &mut Vec<u8>| {
            o.extend(4u32.to_le_bytes());
            o.extend(n.to_le_bytes());
        }
    }

    #[test]
    fn lit_un_modele_a_attention_groupee() {
        let arch = |o: &mut Vec<u8>| {
            o.extend(8u32.to_le_bytes());
            s(o, "llama");
        };
        let jetons = |o: &mut Vec<u8>| {
            o.extend(9u32.to_le_bytes());
            o.extend(8u32.to_le_bytes());
            o.extend(2u64.to_le_bytes());
            s(o, "<s>");
            s(o, "</s>");
        };
        let (a, b, c, d, e) = (u32v(32), u32v(32), u32v(8), u32v(4096), u32v(131072));
        let reel = |o: &mut Vec<u8>| {
            o.extend(6u32.to_le_bytes());
            o.extend(1e-5f32.to_le_bytes());
        };
        let octets = entete(&[
            ("general.architecture", &arch),
            ("tokenizer.ggml.tokens", &jetons),
            ("llama.attention.layer_norm_rms_epsilon", &reel),
            ("llama.block_count", &a),
            ("llama.attention.head_count", &b),
            ("llama.attention.head_count_kv", &c),
            ("llama.embedding_length", &d),
            ("llama.context_length", &e),
        ]);
        let g = depuis(&mut Cursor::new(octets)).unwrap();
        assert_eq!(g, Gabarit { architecture: "llama".into(), contexte_max: Some(131072), k_par_jeton: 32 * 8 * 128, v_par_jeton: 32 * 8 * 128, fenetre: None, part_lue: 1.0, part_experts: 0.0, experts_actifs: 1.0 });
    }

    #[test]
    fn compte_les_tetes_par_couche_des_modeles_hybrides() {
        let arch = |o: &mut Vec<u8>| {
            o.extend(8u32.to_le_bytes());
            s(o, "hyb");
        };
        let kv = |o: &mut Vec<u8>| {
            o.extend(9u32.to_le_bytes());
            o.extend(4u32.to_le_bytes());
            o.extend(4u64.to_le_bytes());
            for n in [0u32, 2, 0, 2] {
                o.extend(n.to_le_bytes());
            }
        };
        let (a, b, k) = (u32v(4), u32v(16), u32v(64));
        let octets = entete(&[("general.architecture", &arch), ("hyb.block_count", &a), ("hyb.attention.head_count", &b), ("hyb.attention.head_count_kv", &kv), ("hyb.attention.key_length", &k), ("hyb.attention.value_length", &k)]);
        let g = depuis(&mut Cursor::new(octets)).unwrap();
        assert_eq!((g.k_par_jeton, g.v_par_jeton, g.contexte_max), (4 * 64, 4 * 64, None));
    }

    #[test]
    fn mesure_la_part_des_poids_lue_par_jeton_d_un_moe() {
        let arch = |o: &mut Vec<u8>| {
            o.extend(8u32.to_le_bytes());
            s(o, "moe");
        };
        let (a, n, u) = (u32v(1), u32v(8), u32v(2));
        let mut o = entete(&[("general.architecture", &arch), ("moe.block_count", &a), ("moe.expert_count", &n), ("moe.expert_used_count", &u)]);
        o[8..16].copy_from_slice(&4u64.to_le_bytes());
        for (nom, debut) in [("token_embd.weight", 0u64), ("blk.0.ffn_up_exps.weight", 100), ("blk.0.attn_q.weight", 900), ("output.weight", 1000)] {
            s(&mut o, nom);
            o.extend(1u32.to_le_bytes());
            o.extend(1u64.to_le_bytes());
            o.extend(0u32.to_le_bytes());
            o.extend(debut.to_le_bytes());
        }
        o.resize(o.len().div_ceil(32) * 32 + 1100, 0);
        let g = depuis(&mut Cursor::new(o)).unwrap();
        assert_eq!((g.experts_actifs, g.part_experts, g.part_lue), (0.25, 800.0 / 1100.0, (200.0 + 100.0 + 100.0) / 1100.0));
    }

    #[test]
    fn refuse_ce_qui_n_est_pas_un_gguf() {
        assert!(depuis(&mut Cursor::new(b"PK\x03\x04aaaaaaaaaaaaaaaaaaaa".to_vec())).is_err());
        assert!(depuis(&mut Cursor::new(b"GGUF".to_vec())).is_err());
    }
}
