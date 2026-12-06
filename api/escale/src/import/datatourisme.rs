use std::{collections::HashSet, io::BufRead};

use ::csv::StringRecord;
use sqlx::PgPool;

use super::{
    LOT,
    csv::{Flux, champ, flux, nombre, position},
};
use crate::{
    geo::{Point, en_france},
    peage::simplifier_texte,
};

const TYPES: [(&str, &str); 31] = [
    ("hotelrestaurant", "Hôtel-restaurant"),
    ("hotel", "Hôtel"),
    ("tablehoteguesthouse", "Chambre d’hôtes"),
    ("guesthouse", "Chambre d’hôtes"),
    ("bedandbreakfast", "Chambre d’hôtes"),
    ("youthhostelandinternationalcenter", "Auberge de jeunesse"),
    ("collectivehostel", "Auberge de jeunesse"),
    ("hostel", "Auberge de jeunesse"),
    ("stopoverorgrouplodge", "Gîte d’étape ou de groupe"),
    ("grouplodging", "Gîte d’étape ou de groupe"),
    ("childrensgite", "Gîte d’enfants"),
    ("cluborholidayvillage", "Village vacances"),
    ("holidayresort", "Résidence de tourisme"),
    ("holidaycentre", "Centre de vacances"),
    ("residentialleisurepark", "Parc résidentiel de loisirs"),
    ("campervanarea", "Aire de camping-car"),
    ("campingcar", "Aire de camping-car"),
    ("rvservicearea", "Aire de camping-car"),
    ("farmcamping", "Camping à la ferme"),
    ("naturalcampingarea", "Aire naturelle de camping"),
    ("camping", "Camping"),
    ("campingandcaravanning", "Camping"),
    ("selfcateringaccommodation", "Gîte ou meublé"),
    ("rentalaccommodation", "Location"),
    ("collectiveaccommodation", "Hébergement collectif"),
    ("accommodation", "Hébergement"),
    ("hebergement", "Hébergement"),
    ("hotellerie", "Hôtel"),
    ("gite", "Gîte ou meublé"),
    ("chambredhotes", "Chambre d’hôtes"),
    ("aubergedejeunesse", "Auberge de jeunesse"),
];

fn libelle(brute: &str) -> Option<&'static str> {
    let noms: Vec<String> = brute
        .split(['|', ',', ';'])
        .map(|c| {
            let c = c.trim();
            simplifier_texte(c.rsplit(['#', '/']).next().unwrap_or(c))
                .replace([' ', '\'', '’', '-'], "")
        })
        .collect();
    TYPES
        .iter()
        .find(|(cle, _)| noms.iter().any(|n| n == cle))
        .map(|(_, l)| *l)
}

#[derive(Debug, PartialEq)]
pub struct Ligne {
    pub id: String,
    pub nom: String,
    pub categorie: String,
    pub adresse: String,
    pub commune: String,
    pub point: Point,
    pub site_web: String,
    pub telephone: String,
}

pub fn premiere_url(s: &str) -> String {
    let Some(i) = s.find("https://") else {
        return String::new();
    };
    s[i..]
        .chars()
        .take_while(|c| !c.is_whitespace() && !"#|;,\"<>'".contains(*c))
        .collect()
}

pub fn premier_telephone(s: &str) -> String {
    let caracteres: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < caracteres.len() {
        let c = caracteres[i];
        if c == '+' || c.is_ascii_digit() {
            let mut j = i;
            let mut chiffres = 0;
            while j < caracteres.len()
                && (caracteres[j].is_ascii_digit() || " .-+()".contains(caracteres[j]))
            {
                if caracteres[j].is_ascii_digit() {
                    chiffres += 1;
                }
                j += 1;
            }
            if (9..=15).contains(&chiffres) {
                return caracteres[i..j]
                    .iter()
                    .collect::<String>()
                    .trim()
                    .to_string();
            }
            i = j.max(i + 1);
        } else {
            i += 1;
        }
    }
    String::new()
}

pub fn lire(octets: &[u8]) -> Result<Vec<Ligne>, String> {
    lire_flux(octets)
}

pub fn lire_flux(r: impl BufRead) -> Result<Vec<Ligne>, String> {
    let Flux {
        entetes,
        mut lecteur,
    } = flux(r)?;
    let col = |noms: &[&str]| position(&entetes, noms);
    let c_nom = col(&["Nom_du_POI", "nom", "label", "name"]);
    let (c_lat, c_lon) = (col(&["Latitude", "lat"]), col(&["Longitude", "lon"]));
    if c_nom.is_none() || c_lat.is_none() || c_lon.is_none() {
        return Err("CSV DATAtourisme : colonnes nom, latitude et longitude attendues".into());
    }
    let c_cat = col(&["Categories_de_POI", "categories", "categorie", "type"]);
    let c_adresse = col(&["Adresse_postale", "adresse"]);
    let c_commune = col(&["Code_postal_et_commune", "commune"]);
    let c_id = col(&["URI_ID_du_POI", "id", "uri"]);
    let c_contacts = col(&["Contacts_du_POI", "contacts"]);
    let mut vus = HashSet::new();
    let mut sortie = Vec::new();
    let mut l = StringRecord::new();
    loop {
        match lecteur.read_record(&mut l) {
            Ok(true) => {}
            Ok(false) => break,
            Err(e) if e.is_io_error() => return Err(format!("lecture interrompue : {e}")),
            Err(_) => continue,
        }
        let categories = champ(&l, c_cat);
        let type_ = libelle(categories);
        if c_cat.is_some() && type_.is_none() {
            continue;
        }
        let nom: String = champ(&l, c_nom).chars().take(200).collect();
        let (Some(lat), Some(lon)) = (nombre(champ(&l, c_lat)), nombre(champ(&l, c_lon))) else {
            continue;
        };
        let point = Point::new(lat, lon);
        if nom.is_empty() || !en_france(point) {
            continue;
        }
        let mut id: String = champ(&l, c_id).chars().take(300).collect();
        if id.is_empty() {
            id = format!("{nom}@{lat:.5},{lon:.5}");
        }
        if !vus.insert(id.clone()) {
            continue;
        }
        let contacts = champ(&l, c_contacts);
        sortie.push(Ligne {
            id,
            nom,
            categorie: type_.unwrap_or_default().to_string(),
            adresse: champ(&l, c_adresse).chars().take(300).collect(),
            commune: champ(&l, c_commune)
                .replace('#', " ")
                .chars()
                .take(200)
                .collect(),
            point,
            site_web: premiere_url(contacts).chars().take(500).collect(),
            telephone: premier_telephone(contacts),
        });
    }
    if sortie.is_empty() {
        return Err("aucun hébergement valide".into());
    }
    Ok(sortie)
}

pub async fn enregistrer(pool: &PgPool, lignes: Vec<Ligne>) -> Result<usize, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM voyage_hebergements")
        .execute(&mut *tx)
        .await?;
    for lot in lignes.chunks(LOT) {
        let texte = |f: fn(&Ligne) -> &String| lot.iter().map(|l| f(l).clone()).collect::<Vec<_>>();
        sqlx::query(
            "INSERT INTO voyage_hebergements (id, nom, categorie, adresse, commune, lat, lon, site_web, telephone)
             SELECT * FROM UNNEST($1::text[], $2::text[], $3::text[], $4::text[], $5::text[], $6::float8[], $7::float8[], $8::text[], $9::text[])
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(texte(|l| &l.id))
        .bind(texte(|l| &l.nom))
        .bind(texte(|l| &l.categorie))
        .bind(texte(|l| &l.adresse))
        .bind(texte(|l| &l.commune))
        .bind(lot.iter().map(|l| l.point.lat).collect::<Vec<_>>())
        .bind(lot.iter().map(|l| l.point.lon).collect::<Vec<_>>())
        .bind(texte(|l| &l.site_web))
        .bind(texte(|l| &l.telephone))
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(lignes.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    pub const CSV: &str = "Nom_du_POI;Categories_de_POI;Latitude;Longitude;Adresse_postale;Code_postal_et_commune;Contacts_du_POI;URI_ID_du_POI
Hôtel du Centre;https://www.datatourisme.fr/ontology/core#Hotel|https://www.datatourisme.fr/ontology/core#Accommodation;47,0250;4,8400;1 place Carnot;21200 Beaune;#+33 3 80 00 00 00#contact@centre.fr#https://hotel-centre.fr/;https://data.datatourisme.fr/1/a
Musée;https://www.datatourisme.fr/ontology/core#Museum;47,02;4,84;;;;https://data.datatourisme.fr/1/b
Camping des Cent Vignes;core#Camping;47,03;4,85;;21200 Beaune;03 80 22 03 91;
Hors France;core#Hotel;40,4;-3,7;;;;https://data.datatourisme.fr/1/c
";

    #[test]
    fn lecture_tolerante() {
        let l = lire(CSV.as_bytes()).unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].nom, "Hôtel du Centre");
        assert_eq!(
            (l[0].categorie.as_str(), l[0].commune.as_str()),
            ("Hôtel", "21200 Beaune")
        );
        assert_eq!(l[0].site_web, "https://hotel-centre.fr/");
        assert_eq!(l[0].telephone, "+33 3 80 00 00 00");
        assert_eq!(l[1].telephone, "03 80 22 03 91");
        assert!(l[1].id.starts_with("Camping des Cent Vignes@47.03000"));
        let sans_categories = lire(b"nom,lat,lon\nGite,47.1,4.9\n").unwrap();
        assert_eq!(sans_categories.len(), 1);
        assert!(lire(b"a,b\n1,2\n").is_err());
    }

    const CORE: &str = "https://www.datatourisme.fr/ontology/core#";

    fn ligne_datagouv(nom: &str, types: &[&str]) -> String {
        let categories: Vec<String> = types.iter().map(|t| format!("{CORE}{t}")).collect();
        format!(
            "\"{nom}\",{},44.5,1.4,1 rue Haute,46000#Cahors,,Créateur,SIT,2026-12-01,{nom}#https://exemple.fr/{nom},,Description,https://data.datatourisme.fr/23/{nom}\n",
            categories.join("|")
        )
    }

    #[test]
    fn export_data_gouv() {
        let mut csv = String::from(
            "Nom_du_POI,Categories_de_POI,Latitude,Longitude,Adresse_postale,Code_postal_et_commune,Covid19_mesures_specifiques,Createur_de_la_donnee,SIT_diffuseur,Date_de_mise_a_jour,Contacts_du_POI,Classements_du_POI,Description,URI_ID_du_POI\n",
        );
        csv += &ligne_datagouv(
            "auberge",
            &[
                "PlaceOfInterest",
                "PointOfInterest",
                "Accommodation",
                "FoodEstablishment",
                "Restaurant",
                "Hotel",
                "HotelRestaurant",
                "HotelTrade",
            ],
        );
        csv += &ligne_datagouv(
            "gite",
            &[
                "PlaceOfInterest",
                "PointOfInterest",
                "Accommodation",
                "RentalAccommodation",
                "SelfCateringAccommodation",
                "House",
            ],
        );
        csv += &ligne_datagouv(
            "aire",
            &[
                "PlaceOfInterest",
                "PointOfInterest",
                "Accommodation",
                "CampingAndCaravanning",
                "CamperVanArea",
            ],
        );
        csv += &ligne_datagouv(
            "brasserie",
            &[
                "PlaceOfInterest",
                "PointOfInterest",
                "FoodEstablishment",
                "Restaurant",
                "HotelTrade",
            ],
        );
        csv += &ligne_datagouv(
            "boutique",
            &[
                "PlaceOfInterest",
                "PointOfInterest",
                "Product",
                "AccommodationProduct",
                "House",
                "Store",
            ],
        );
        let l = lire(csv.as_bytes()).unwrap();
        let types: Vec<(&str, &str)> = l
            .iter()
            .map(|x| (x.nom.as_str(), x.categorie.as_str()))
            .collect();
        assert_eq!(
            types,
            [
                ("auberge", "Hôtel-restaurant"),
                ("gite", "Gîte ou meublé"),
                ("aire", "Aire de camping-car")
            ]
        );
        assert_eq!(l[0].site_web, "https://exemple.fr/auberge");
        assert_eq!(l[0].id, "https://data.datatourisme.fr/23/auberge");
        assert_eq!(l[0].commune, "46000 Cahors");
    }

    struct Coupe<'a>(&'a [u8]);

    impl std::io::Read for Coupe<'_> {
        fn read(&mut self, tampon: &mut [u8]) -> std::io::Result<usize> {
            if self.0.is_empty() {
                return Err(std::io::Error::other("connexion coupée"));
            }
            let n = tampon.len().min(self.0.len());
            tampon[..n].copy_from_slice(&self.0[..n]);
            self.0 = &self.0[n..];
            Ok(n)
        }
    }

    #[test]
    fn coupure_fait_echouer_l_import() {
        let e = lire_flux(std::io::BufReader::new(Coupe(CSV.as_bytes()))).unwrap_err();
        assert!(e.contains("connexion coupée"), "{e}");
    }
}
