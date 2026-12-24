use axum::{
    extract::{Query, State},
    response::Response,
};
use chrono::NaiveDate;
use commun::evenements::{Donnees, Evenement, Trajet};
use serde::Serialize;
use sqlx::{PgConnection, PgPool};

use crate::{
    agregats,
    domaines::sans_acces,
    etat::AppState,
    garde::Personne,
    http::{bd, ok},
    periode::{Demande, Intervalle, Plage},
};

pub const TRAJETS: &str = "virage.trajets";
pub const SANS_DESTINATION: &str = "virage.sans_destination";
pub const METRES: &str = "virage.metres";
pub const CONDUITE: &str = "virage.conduite_secondes";
pub const ARRET: &str = "virage.arret_secondes";
pub const BOUCHONS: &str = "virage.bouchons_secondes";
pub const NUIT: &str = "virage.nuit_secondes";
pub const DETOURS: &str = "virage.detours";
pub const GAGNE: &str = "virage.gagne_secondes";
pub const RECALCULS: &str = "virage.recalculs";
pub const CARBURANT: &str = "virage.carburant_cents";
pub const PEAGE: &str = "virage.peage_cents";
pub const TRAJET_MAX: &str = "virage.trajet_max";
pub const SANS_PAUSE_MAX: &str = "virage.sans_pause_max";
pub const VITESSE_MAX: &str = "virage.vitesse_max";

async fn compter(
    tx: &mut PgConnection,
    sub: &str,
    jour: NaiveDate,
    t: &Trajet,
) -> Result<(), sqlx::Error> {
    for (stat, n) in [
        (TRAJETS, 1),
        (SANS_DESTINATION, u32::from(t.sans_destination)),
        (METRES, t.distance_m),
        (CONDUITE, t.conduite_s),
        (ARRET, t.arret_s),
        (BOUCHONS, t.bouchons_s),
        (NUIT, t.nuit_s),
        (DETOURS, t.detours),
        (GAGNE, t.gagne_s),
        (RECALCULS, t.recalculs),
        (CARBURANT, t.carburant_cents),
        (PEAGE, t.peage_cents),
    ] {
        if n > 0 {
            agregats::ajouter(&mut *tx, sub, jour, stat, "", i64::from(n)).await?;
        }
    }
    for (stat, n) in [
        (TRAJET_MAX, t.distance_m),
        (SANS_PAUSE_MAX, t.sans_pause_s),
        (VITESSE_MAX, t.vitesse_max_kmh),
    ] {
        if n > 0 {
            agregats::maximum(&mut *tx, sub, jour, stat, "", i64::from(n)).await?;
        }
    }
    Ok(())
}

async fn effacer(tx: &mut PgConnection, sub: &str) -> Result<(), sqlx::Error> {
    for sql in [
        "DELETE FROM evenements WHERE sub = $1 AND source = 'virage'",
        "DELETE FROM agregats_jour WHERE sub = $1 AND stat LIKE 'virage.%'",
        "DELETE FROM partages_stats WHERE sub = $1 AND stat LIKE 'virage.%'",
        "DELETE FROM partages_trophees p USING trophees t
        WHERE p.sub = $1 AND t.id = p.trophee AND t.stat LIKE 'virage.%'",
        "DELETE FROM deblocages d USING trophees t
        WHERE d.sub = $1 AND t.id = d.trophee AND t.stat LIKE 'virage.%'",
        "UPDATE recaps SET contenu = contenu - 'virage' WHERE sub = $1",
    ] {
        sqlx::query(sql).bind(sub).execute(&mut *tx).await?;
    }
    Ok(())
}

pub async fn appliquer(
    tx: &mut PgConnection,
    e: &Evenement,
    jour: NaiveDate,
) -> Result<(), sqlx::Error> {
    match &e.donnees {
        Donnees::VirageTrajet(t) => compter(tx, &e.sub, jour, t).await,
        Donnees::VirageEffacement {} => effacer(tx, &e.sub).await,
        _ => Ok(()),
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Journee {
    pub day: NaiveDate,
    pub meters: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Stats {
    pub access: bool,
    #[serde(flatten)]
    pub intervalle: Intervalle,
    pub trips: i64,
    pub trips_without_destination: i64,
    pub meters: i64,
    pub driving_seconds: i64,
    pub stopped_seconds: i64,
    pub traffic_seconds: i64,
    pub night_seconds: i64,
    pub average_speed_kmh: Option<i64>,
    pub top_speed_kmh: i64,
    pub detours: i64,
    pub saved_seconds: i64,
    pub reroutes: i64,
    pub fuel_cents: i64,
    pub toll_cents: i64,
    pub longest_trip_meters: i64,
    pub longest_drive_seconds: i64,
    pub biggest_day: Option<Journee>,
}

pub async fn lire(pool: &PgPool, sub: &str, plage: &Plage) -> Result<Stats, sqlx::Error> {
    let intervalle = plage.intervalle_de(pool, sub).await?;
    let (du, au) = (intervalle.from, intervalle.to);
    let somme = |stat| agregats::somme(pool, sub, stat, du, au);
    let plus_grande = |stat| agregats::plus_grande(pool, sub, stat, du, au);
    let meters = somme(METRES).await?;
    let driving_seconds = somme(CONDUITE).await?;
    Ok(Stats {
        access: true,
        intervalle,
        trips: somme(TRAJETS).await?,
        trips_without_destination: somme(SANS_DESTINATION).await?,
        meters,
        driving_seconds,
        stopped_seconds: somme(ARRET).await?,
        traffic_seconds: somme(BOUCHONS).await?,
        night_seconds: somme(NUIT).await?,
        average_speed_kmh: (driving_seconds > 0)
            .then(|| (meters as f64 * 3.6 / driving_seconds as f64).round() as i64),
        top_speed_kmh: plus_grande(VITESSE_MAX).await?,
        detours: somme(DETOURS).await?,
        saved_seconds: somme(GAGNE).await?,
        reroutes: somme(RECALCULS).await?,
        fuel_cents: somme(CARBURANT).await?,
        toll_cents: somme(PEAGE).await?,
        longest_trip_meters: plus_grande(TRAJET_MAX).await?,
        longest_drive_seconds: plus_grande(SANS_PAUSE_MAX).await?,
        biggest_day: agregats::max_jour(pool, sub, METRES, du, au)
            .await?
            .map(|(day, meters)| Journee { day, meters }),
    })
}

pub async fn voir(
    State(state): State<AppState>,
    p: Personne,
    Query(demande): Query<Demande>,
) -> Result<Response, Response> {
    if !p.droits.virage {
        return Ok(sans_acces());
    }
    let plage = demande.plage(&state).await?;
    Ok(ok(&lire(state.pool(), p.sub(), &plage)
        .await
        .map_err(bd)?))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::{
        file::Issue,
        testutil::{Env, env},
    };

    const SUB: &str = "sub-elsa";

    fn trajet(distance_m: u32, conduite_s: u32, vitesse_max_kmh: u32) -> Trajet {
        Trajet {
            distance_m,
            conduite_s,
            vitesse_max_kmh,
            sans_pause_s: conduite_s,
            ..Trajet::default()
        }
    }

    async fn conductrice() -> Option<Env> {
        let e = env().await?;
        e.droits
            .lock()
            .unwrap()
            .insert(SUB.into(), vec!["access", "virage:access"]);
        Some(e)
    }

    async fn mois(e: &Env) -> Value {
        e.get("elsa", "/virage?period=month&date=2026-12-10")
            .await
            .json()
    }

    #[tokio::test]
    async fn trajets_avec_et_sans_destination_comptes_une_seule_fois() {
        let Some(e) = conductrice().await else { return };
        let autoroute = Trajet {
            arret_s: 300,
            bouchons_s: 900,
            nuit_s: 1200,
            detours: 1,
            gagne_s: 420,
            recalculs: 2,
            carburant_cents: 1450,
            peage_cents: 980,
            ..trajet(180_000, 7200, 131)
        };
        let ville = Trajet {
            sans_destination: true,
            ..trajet(12_000, 1800, 72)
        };
        for (id, date, t, attendue) in [
            ("v1", "2026-12-10T18:00:00Z", &autoroute, Issue::Applique),
            ("v2", "2026-12-11T09:00:00Z", &ville, Issue::Applique),
            ("v2", "2026-12-11T09:00:00Z", &ville, Issue::Doublon),
            ("v3", "2026-11-30T09:00:00Z", &ville, Issue::Applique),
        ] {
            let d = Donnees::VirageTrajet(t.clone());
            assert_eq!(e.recevoir(id, SUB, date, false, d).await, attendue);
        }
        assert_eq!(
            mois(&e).await,
            json!({
                "access": true,
                "period": "month",
                "from": "2026-12-01",
                "to": "2026-12-31",
                "trips": 2,
                "trips_without_destination": 1,
                "meters": 192_000,
                "driving_seconds": 9000,
                "stopped_seconds": 300,
                "traffic_seconds": 900,
                "night_seconds": 1200,
                "average_speed_kmh": 77,
                "top_speed_kmh": 131,
                "detours": 1,
                "saved_seconds": 420,
                "reroutes": 2,
                "fuel_cents": 1450,
                "toll_cents": 980,
                "longest_trip_meters": 180_000,
                "longest_drive_seconds": 7200,
                "biggest_day": {"day": "2026-12-10", "meters": 180_000},
            })
        );
        let vide = e
            .get("elsa", "/virage?period=day&date=2026-12-01")
            .await
            .json();
        assert_eq!(vide["average_speed_kmh"], Value::Null);
        assert_eq!(vide["biggest_day"], Value::Null);
        let choisie = e
            .get(
                "elsa",
                "/virage?period=custom&from=2026-11-30&to=2026-12-10",
            )
            .await
            .json();
        assert_eq!(
            (&choisie["period"], &choisie["from"], &choisie["to"]),
            (&json!("custom"), &json!("2026-11-30"), &json!("2026-12-10"))
        );
        assert_eq!(choisie["meters"], 192_000);
        assert_eq!(choisie["trips"], 2);
        let refus = e.get("elsa", "/virage?period=custom&from=2026-12-10").await;
        assert_eq!(refus.statut, 400);
        assert_eq!(
            e.get("diane", "/virage").await.json(),
            json!({"access": false})
        );
        let admin = e
            .get(
                "admin",
                "/admin/people/sub-elsa/virage?period=month&date=2026-12-10",
            )
            .await
            .json();
        assert_eq!(admin, mois(&e).await);
    }

    #[tokio::test]
    async fn effacement_limite_aux_trajets_de_la_personne() {
        let Some(e) = conductrice().await else { return };
        let pool = e.state.pool();
        e.remplir("elsa").await;
        for (id, sub) in [("a", SUB), ("b", "sub-bruno")] {
            let d = Donnees::VirageTrajet(trajet(5000, 600, 50));
            e.recevoir(id, sub, "2026-12-10T18:00:00Z", false, d).await;
        }
        for sql in [
            "INSERT INTO partages_stats (sub, stat) VALUES ($1, 'virage.distance')",
            "UPDATE recaps SET contenu = contenu || '{\"virage\": {\"trips\": 1}}' WHERE sub = $1",
            "WITH t AS (
                INSERT INTO trophees (cle, nom, description, icone, genre, stat, periode, seuils, ordre)
                VALUES ('route', 'Route', 'Des kilomètres.', 'voiture', 'paliers', 'virage.distance', 'total', '{1000}', 99)
                RETURNING id
            ), d AS (
                INSERT INTO deblocages (sub, trophee, palier, date_deblocage) SELECT $1, id, 1, '2026-12-10' FROM t
            )
            INSERT INTO partages_trophees (sub, trophee) SELECT $1, id FROM t",
        ] {
            sqlx::query(sql).bind(SUB).execute(pool).await.unwrap();
        }
        assert_eq!(mois(&e).await["trips"], 1);
        let avant = e.lignes_de(SUB).await;
        let efface = Donnees::VirageEffacement {};
        let issue = e
            .recevoir("c", SUB, "2026-12-12T18:00:00Z", false, efface)
            .await;
        assert_eq!(issue, Issue::Applique);
        assert_eq!(mois(&e).await["trips"], 0);
        let ecarts: Vec<(&str, i64)> = avant
            .iter()
            .zip(e.lignes_de(SUB).await)
            .filter(|(a, b)| a.1 != b.1)
            .map(|(a, b)| (a.0, a.1 - b.1))
            .collect();
        assert_eq!(
            ecarts,
            [
                ("evenements", 1),
                ("agregats_jour", 6),
                ("deblocages", 1),
                ("partages_stats", 1),
                ("partages_trophees", 1),
            ]
        );
        let recaps: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM recaps WHERE sub = $1 AND NOT contenu ? 'virage' AND contenu ? 'marque'",
        )
        .bind(SUB)
        .fetch_one(pool)
        .await
        .unwrap();
        assert_eq!(recaps, 1);
        let bruno: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM evenements WHERE sub = 'sub-bruno'")
                .fetch_one(pool)
                .await
                .unwrap();
        assert_eq!(bruno, 1);
    }
}
