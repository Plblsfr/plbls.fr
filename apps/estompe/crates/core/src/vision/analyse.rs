use std::path::Path;

use image::{imageops::FilterType, DynamicImage, RgbImage};
use serde::Serialize;
use tract_onnx::prelude::*;

type Plan = TypedRunnableModel<TypedModel>;

const MOYENNE: [f32; 3] = [0.481_454_66, 0.457_827_5, 0.408_210_73];
const ECART: [f32; 3] = [0.268_629_54, 0.261_302_6, 0.275_777_1];
const COTE_CLIP: u32 = 224;
const COTE_YUNET: u32 = 640;
const COTE_SFACE: u32 = 112;
const SEUIL_VISAGE: f32 = 0.85;
const VISAGE_MIN: f32 = 24.0;
const PROBA_MIN: f32 = 0.08;
const ETIQUETTES_MAX: usize = 5;
const MODELE_ARCFACE: [[f32; 2]; 5] = [
    [38.2946, 51.6963],
    [73.5318, 51.5014],
    [56.0252, 71.7366],
    [41.5493, 92.3655],
    [70.7299, 92.2041],
];

const NOMS: &str = include_str!("etiquettes.txt");
const VECTEURS: &[u8] = include_bytes!("etiquettes.bin");

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Etiquette {
    pub label: String,
    pub score: f32,
}

#[derive(Serialize, Debug, Clone)]
pub struct Visage {
    #[serde(rename = "box")]
    pub cadre: [f32; 4],
    pub embedding: Vec<f32>,
}

#[derive(Serialize, Debug)]
pub struct Resultat {
    pub labels: Vec<Etiquette>,
    pub faces: Vec<Visage>,
}

#[derive(Debug, Clone, Copy)]
pub struct Detection {
    pub x: f32,
    pub y: f32,
    pub l: f32,
    pub h: f32,
    pub score: f32,
    pub points: [[f32; 2]; 5],
}

pub struct Moteurs {
    clip: Plan,
    yunet: Plan,
    sface: Plan,
    noms: Vec<&'static str>,
    vecteurs: Vec<Vec<f32>>,
}

fn plan(chemin: &Path, forme: [usize; 4]) -> Result<Plan, String> {
    tract_onnx::onnx()
        .model_for_path(chemin)
        .and_then(|m| m.with_input_fact(0, f32::fact(forme).into()))
        .and_then(|m| m.into_optimized())
        .and_then(|m| m.into_runnable())
        .map_err(|e| format!("{} : {e}", chemin.display()))
}

pub fn normaliser(v: &mut [f32]) {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if n > 0.0 {
        v.iter_mut().for_each(|x| *x /= n);
    }
}

pub fn vocabulaire() -> (Vec<&'static str>, Vec<Vec<f32>>) {
    let noms: Vec<&str> = NOMS.lines().filter(|l| !l.is_empty()).collect();
    let dim = VECTEURS.len() / noms.len();
    let vecteurs = VECTEURS
        .chunks(dim)
        .map(|c| {
            let mut v: Vec<f32> = c.iter().map(|b| *b as i8 as f32).collect();
            normaliser(&mut v);
            v
        })
        .collect();
    (noms, vecteurs)
}

pub fn etiquettes(embedding: &[f32], noms: &[&str], vecteurs: &[Vec<f32>]) -> Vec<Etiquette> {
    let mut e = embedding.to_vec();
    normaliser(&mut e);
    let sims: Vec<f32> = vecteurs
        .iter()
        .map(|v| v.iter().zip(&e).map(|(a, b)| a * b).sum::<f32>() * 100.0)
        .collect();
    let max = sims.iter().copied().fold(f32::MIN, f32::max);
    let exp: Vec<f32> = sims.iter().map(|s| (s - max).exp()).collect();
    let somme: f32 = exp.iter().sum();
    let mut p: Vec<(usize, f32)> = exp.iter().map(|x| x / somme).enumerate().collect();
    p.sort_by(|a, b| b.1.total_cmp(&a.1));
    p.into_iter()
        .take(ETIQUETTES_MAX)
        .filter(|(_, s)| *s >= PROBA_MIN)
        .map(|(i, s)| Etiquette {
            label: noms[i].to_string(),
            score: (s * 1000.0).round() / 1000.0,
        })
        .collect()
}

fn tenseur(l: usize, h: usize, valeur: impl Fn(usize, usize, usize) -> f32) -> Tensor {
    tract_ndarray::Array4::from_shape_fn((1, 3, h, l), |(_, c, y, x)| valeur(c, x, y)).into()
}

pub fn entree_clip(img: &RgbImage) -> Tensor {
    let (l, h) = img.dimensions();
    let e = COTE_CLIP as f32 / l.min(h) as f32;
    let (nl, nh) = (
        ((l as f32 * e).round() as u32).max(COTE_CLIP),
        ((h as f32 * e).round() as u32).max(COTE_CLIP),
    );
    let r = image::imageops::resize(img, nl, nh, FilterType::CatmullRom);
    let (ox, oy) = ((nl - COTE_CLIP) / 2, (nh - COTE_CLIP) / 2);
    tenseur(COTE_CLIP as usize, COTE_CLIP as usize, |c, x, y| {
        let p = r.get_pixel(ox + x as u32, oy + y as u32)[c] as f32 / 255.0;
        (p - MOYENNE[c]) / ECART[c]
    })
}

fn iou(a: &Detection, b: &Detection) -> f32 {
    let x1 = a.x.max(b.x);
    let y1 = a.y.max(b.y);
    let x2 = (a.x + a.l).min(b.x + b.l);
    let y2 = (a.y + a.h).min(b.y + b.h);
    let inter = (x2 - x1).max(0.0) * (y2 - y1).max(0.0);
    let union = a.l * a.h + b.l * b.h - inter;
    if union <= 0.0 {
        0.0
    } else {
        inter / union
    }
}

pub fn decoder_yunet(sorties: &[&[f32]], cote: u32, seuil: f32) -> Vec<Detection> {
    let mut trouves = vec![];
    for (k, pas) in [8u32, 16, 32].into_iter().enumerate() {
        let (cls, obj, cadre, points) =
            (sorties[k], sorties[3 + k], sorties[6 + k], sorties[9 + k]);
        let colonnes = cote / pas;
        let p = pas as f32;
        for i in 0..cls.len() {
            let score = (cls[i].clamp(0.0, 1.0) * obj[i].clamp(0.0, 1.0)).sqrt();
            if score < seuil {
                continue;
            }
            let (c, r) = ((i as u32 % colonnes) as f32, (i as u32 / colonnes) as f32);
            let cx = (c + cadre[i * 4]) * p;
            let cy = (r + cadre[i * 4 + 1]) * p;
            let l = cadre[i * 4 + 2].exp() * p;
            let h = cadre[i * 4 + 3].exp() * p;
            let mut pts = [[0f32; 2]; 5];
            for (n, pt) in pts.iter_mut().enumerate() {
                *pt = [
                    (points[i * 10 + 2 * n] + c) * p,
                    (points[i * 10 + 2 * n + 1] + r) * p,
                ];
            }
            trouves.push(Detection {
                x: cx - l / 2.0,
                y: cy - h / 2.0,
                l,
                h,
                score,
                points: pts,
            });
        }
    }
    trouves.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut gardes: Vec<Detection> = vec![];
    for d in trouves {
        if gardes.iter().all(|g| iou(g, &d) < 0.3) {
            gardes.push(d);
        }
    }
    gardes
}

pub fn similitude(src: &[[f32; 2]; 5], dst: &[[f32; 2]; 5]) -> [f32; 4] {
    let n = 5.0;
    let (mx, my) = (
        src.iter().map(|p| p[0]).sum::<f32>() / n,
        src.iter().map(|p| p[1]).sum::<f32>() / n,
    );
    let (mu, mv) = (
        dst.iter().map(|p| p[0]).sum::<f32>() / n,
        dst.iter().map(|p| p[1]).sum::<f32>() / n,
    );
    let (mut sxx, mut num_a, mut num_b) = (0f32, 0f32, 0f32);
    for (s, d) in src.iter().zip(dst) {
        let (x, y, u, v) = (s[0] - mx, s[1] - my, d[0] - mu, d[1] - mv);
        sxx += x * x + y * y;
        num_a += x * u + y * v;
        num_b += x * v - y * u;
    }
    let (a, b) = (num_a / sxx, num_b / sxx);
    [a, b, mu - (a * mx - b * my), mv - (b * mx + a * my)]
}

pub fn aligner(img: &RgbImage, points: &[[f32; 2]; 5]) -> RgbImage {
    let [a, b, tx, ty] = similitude(points, &MODELE_ARCFACE);
    let d = a * a + b * b;
    let (l, h) = img.dimensions();
    RgbImage::from_fn(COTE_SFACE, COTE_SFACE, |u, v| {
        let (u, v) = (u as f32 - tx, v as f32 - ty);
        let x = (a * u + b * v) / d;
        let y = (-b * u + a * v) / d;
        if x < 0.0 || y < 0.0 || x > (l - 1) as f32 || y > (h - 1) as f32 {
            return image::Rgb([0, 0, 0]);
        }
        let (x0, y0) = (x.floor() as u32, y.floor() as u32);
        let (x1, y1) = ((x0 + 1).min(l - 1), (y0 + 1).min(h - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let mut sortie = [0u8; 3];
        for (c, s) in sortie.iter_mut().enumerate() {
            let p = |xx, yy| img.get_pixel(xx, yy)[c] as f32;
            let haut = p(x0, y0) * (1.0 - fx) + p(x1, y0) * fx;
            let bas = p(x0, y1) * (1.0 - fx) + p(x1, y1) * fx;
            *s = (haut * (1.0 - fy) + bas * fy).round().clamp(0.0, 255.0) as u8;
        }
        image::Rgb(sortie)
    })
}

impl Moteurs {
    pub fn charger(dossier: &Path) -> Result<Self, String> {
        let [clip, yunet, sface] = &super::MODELES;
        let (noms, vecteurs) = vocabulaire();
        Ok(Self {
            clip: plan(
                &dossier.join(clip.fichier),
                [1, 3, COTE_CLIP as usize, COTE_CLIP as usize],
            )?,
            yunet: plan(
                &dossier.join(yunet.fichier),
                [1, 3, COTE_YUNET as usize, COTE_YUNET as usize],
            )?,
            sface: plan(
                &dossier.join(sface.fichier),
                [1, 3, COTE_SFACE as usize, COTE_SFACE as usize],
            )?,
            noms,
            vecteurs,
        })
    }

    pub fn embedding_clip(&self, img: &RgbImage) -> Result<Vec<f32>, String> {
        let r = self
            .clip
            .run(tvec!(entree_clip(img).into()))
            .map_err(|e| e.to_string())?;
        Ok(r[0].as_slice::<f32>().map_err(|e| e.to_string())?.to_vec())
    }

    pub fn detecter(&self, img: &RgbImage) -> Result<Vec<Detection>, String> {
        let (l, h) = img.dimensions();
        let e = COTE_YUNET as f32 / l.max(h) as f32;
        let (nl, nh) = (
            ((l as f32 * e).round() as u32).clamp(1, COTE_YUNET),
            ((h as f32 * e).round() as u32).clamp(1, COTE_YUNET),
        );
        let r = image::imageops::resize(img, nl, nh, FilterType::Triangle);
        let entree = tenseur(COTE_YUNET as usize, COTE_YUNET as usize, |c, x, y| {
            if x as u32 >= nl || y as u32 >= nh {
                0.0
            } else {
                r.get_pixel(x as u32, y as u32)[2 - c] as f32
            }
        });
        let sorties = self
            .yunet
            .run(tvec!(entree.into()))
            .map_err(|e| e.to_string())?;
        let tranches: Vec<&[f32]> = sorties
            .iter()
            .map(|t| t.as_slice::<f32>())
            .collect::<Result<_, _>>()
            .map_err(|e| e.to_string())?;
        if tranches.len() != 12 {
            return Err("sorties de YuNet inattendues".into());
        }
        Ok(decoder_yunet(&tranches, COTE_YUNET, SEUIL_VISAGE)
            .into_iter()
            .map(|d| Detection {
                x: d.x / e,
                y: d.y / e,
                l: d.l / e,
                h: d.h / e,
                score: d.score,
                points: d.points.map(|[x, y]| [x / e, y / e]),
            })
            .filter(|d| d.l >= VISAGE_MIN && d.h >= VISAGE_MIN)
            .take(40)
            .collect())
    }

    pub fn empreinte(&self, visage: &RgbImage) -> Result<Vec<f32>, String> {
        let entree = tenseur(COTE_SFACE as usize, COTE_SFACE as usize, |c, x, y| {
            visage.get_pixel(x as u32, y as u32)[c] as f32
        });
        let r = self
            .sface
            .run(tvec!(entree.into()))
            .map_err(|e| e.to_string())?;
        let mut v = r[0].as_slice::<f32>().map_err(|e| e.to_string())?.to_vec();
        normaliser(&mut v);
        Ok(v)
    }

    pub fn analyser_image(&self, img: &DynamicImage) -> Result<Resultat, String> {
        let rgb = img.to_rgb8();
        let (l, h) = (rgb.width() as f32, rgb.height() as f32);
        let labels = etiquettes(&self.embedding_clip(&rgb)?, &self.noms, &self.vecteurs);
        let mut faces = vec![];
        for d in self.detecter(&rgb)? {
            let embedding = self.empreinte(&aligner(&rgb, &d.points))?;
            let cadre = [
                (d.x / l).clamp(0.0, 1.0),
                (d.y / h).clamp(0.0, 1.0),
                (d.l / l).min(1.0),
                (d.h / h).min(1.0),
            ];
            faces.push(Visage {
                cadre: cadre.map(|v| (v * 10_000.0).round() / 10_000.0),
                embedding,
            });
        }
        Ok(Resultat { labels, faces })
    }

    pub fn analyser(&self, octets: &[u8]) -> Result<Resultat, String> {
        let img = image::load_from_memory(octets).map_err(|e| format!("image illisible : {e}"))?;
        self.analyser_image(&img)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vocabulaire_coherent() {
        let (noms, vecteurs) = vocabulaire();
        assert_eq!(noms.len(), vecteurs.len());
        assert_eq!(VECTEURS.len(), noms.len() * 512);
        assert!(noms.contains(&"plage") && noms.contains(&"chien"));
        let e = etiquettes(
            &vecteurs[noms.iter().position(|n| *n == "chien").unwrap()],
            &noms,
            &vecteurs,
        );
        assert_eq!(e[0].label, "chien");
        assert!(e.len() <= ETIQUETTES_MAX);
    }

    #[test]
    fn similitude_retrouve_une_rotation_et_une_echelle() {
        let src = MODELE_ARCFACE.map(|[x, y]| [x * 2.0 + 10.0, y * 2.0 + 5.0]);
        let [a, b, tx, ty] = similitude(&src, &MODELE_ARCFACE);
        assert!((a - 0.5).abs() < 1e-4 && b.abs() < 1e-4);
        assert!((tx + 5.0).abs() < 1e-3 && (ty + 2.5).abs() < 1e-3);
    }

    #[test]
    fn yunet_decode_et_supprime_les_doublons() {
        let n8 = 80 * 80;
        let mut cls = vec![0f32; n8];
        let mut obj = vec![0f32; n8];
        cls[81] = 0.99;
        obj[81] = 0.99;
        cls[82] = 0.95;
        obj[82] = 0.95;
        let mut cadre = vec![0f32; n8 * 4];
        for i in [81, 82] {
            cadre[i * 4 + 2] = 2f32.ln();
            cadre[i * 4 + 3] = 2f32.ln();
        }
        let points = vec![0f32; n8 * 10];
        let vide16 = vec![0f32; 40 * 40];
        let vide32 = vec![0f32; 20 * 20];
        let c16 = vec![0f32; 40 * 40 * 4];
        let c32 = vec![0f32; 20 * 20 * 4];
        let p16 = vec![0f32; 40 * 40 * 10];
        let p32 = vec![0f32; 20 * 20 * 10];
        let s: Vec<&[f32]> = vec![
            &cls, &vide16, &vide32, &obj, &vide16, &vide32, &cadre, &c16, &c32, &points, &p16, &p32,
        ];
        let d = decoder_yunet(&s, 640, 0.9);
        assert_eq!(d.len(), 1, "{d:?}");
        assert!(
            d[0].x.abs() < 1e-3
                && d[0].y.abs() < 1e-3
                && (d[0].l - 16.0).abs() < 1e-3
                && d[0].score > 0.98
        );
    }

    #[test]
    #[ignore = "modèles réels : VISION_MODELES=<dossier> et VISION_IMAGES=<dossier>"]
    fn modeles_reels() {
        let d = std::env::var("VISION_MODELES").unwrap();
        let m = Moteurs::charger(Path::new(&d)).unwrap();
        let images = std::env::var("VISION_IMAGES").unwrap();
        let lire = |n: &str| std::fs::read(Path::new(&images).join(n)).unwrap();
        let fruits = m.analyser(&lire("fruits.jpg")).unwrap();
        assert_eq!(fruits.labels[0].label, "fruit");
        let lena = m.analyser(&lire("lena.jpg")).unwrap();
        assert_eq!(
            lena.faces.len(),
            1,
            "{:?}",
            lena.faces.iter().map(|f| f.cadre).collect::<Vec<_>>()
        );
        let messi = m.analyser(&lire("messi5.jpg")).unwrap();
        assert_eq!(messi.labels[0].label, "football");
        let img = image::load_from_memory(&lire("lena.jpg")).unwrap();
        let miroir = DynamicImage::ImageRgb8(image::imageops::flip_horizontal(&img.to_rgb8()));
        let petit = img.resize(256, 256, FilterType::Triangle);
        let a = &lena.faces[0].embedding;
        let b = &m.analyser_image(&miroir).unwrap().faces[0].embedding;
        let c = &m.analyser_image(&petit).unwrap().faces[0].embedding;
        let cos = |x: &[f32], y: &[f32]| x.iter().zip(y).map(|(p, q)| p * q).sum::<f32>();
        assert!(cos(a, b) > 0.5, "miroir {}", cos(a, b));
        assert!(cos(a, c) > 0.5, "réduite {}", cos(a, c));
        let autre = m.analyser(&lire("messi5.jpg")).unwrap();
        for f in &autre.faces {
            assert!(
                cos(a, &f.embedding) < 0.3,
                "inconnu {}",
                cos(a, &f.embedding)
            );
        }
    }
}
