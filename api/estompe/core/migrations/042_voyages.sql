CREATE TABLE voyage_vehicules (
    id           uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id      uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    nom          text NOT NULL,
    carburant    text NOT NULL CHECK (carburant IN ('gazole','sp95','sp98','e10','e85','gplc')),
    conso_l_100  double precision NOT NULL CHECK (conso_l_100 > 0 AND conso_l_100 <= 40),
    autonomie_km integer NOT NULL CHECK (autonomie_km BETWEEN 50 AND 3000),
    classe_peage smallint NOT NULL DEFAULT 1 CHECK (classe_peage BETWEEN 1 AND 5),
    created_at   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX voyage_vehicules_user ON voyage_vehicules (user_id);

CREATE TABLE voyages (
    id                     uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id                uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    titre                  text NOT NULL,
    vehicule_id            uuid REFERENCES voyage_vehicules(id) ON DELETE SET NULL,
    pauses_actives         boolean NOT NULL DEFAULT true,
    pause_toutes_min       smallint NOT NULL DEFAULT 120 CHECK (pause_toutes_min BETWEEN 30 AND 480),
    pause_duree_min        smallint NOT NULL DEFAULT 20 CHECK (pause_duree_min BETWEEN 5 AND 120),
    prix_litre_manuel_mil  integer CHECK (prix_litre_manuel_mil BETWEEN 100 AND 9999),
    calcul                 jsonb,
    calcule_at             timestamptz,
    created_at             timestamptz NOT NULL DEFAULT now(),
    updated_at             timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX voyages_user ON voyages (user_id, updated_at DESC);

CREATE TABLE voyage_etapes (
    id                    uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    voyage_id             uuid NOT NULL REFERENCES voyages(id) ON DELETE CASCADE,
    position              smallint NOT NULL,
    type                  text NOT NULL CHECK (type IN ('depart','arret','passage','nuit','destination')),
    nom                   text NOT NULL DEFAULT '',
    lat                   double precision,
    lon                   double precision,
    depart_at             timestamptz,
    duree_min             smallint,
    nuit_heure_limite_min smallint CHECK (nuit_heure_limite_min BETWEEN 0 AND 1439),
    nuit_conduite_max_min smallint CHECK (nuit_conduite_max_min BETWEEN 30 AND 900),
    nuit_distance_max_km  smallint CHECK (nuit_distance_max_km BETWEEN 10 AND 2000),
    nuit_point_lat        double precision,
    nuit_point_lon        double precision,
    nuit_rayon_km         smallint NOT NULL DEFAULT 15 CHECK (nuit_rayon_km BETWEEN 1 AND 50),
    reprise_min           smallint NOT NULL DEFAULT 480 CHECK (reprise_min BETWEEN 0 AND 1439),
    hebergement_id        text,
    hebergement_nom       text,
    hebergement_site      text,
    hotel_prix_nuit_cents integer CHECK (hotel_prix_nuit_cents BETWEEN 0 AND 10000000),
    hotel_nuits           smallint NOT NULL DEFAULT 1 CHECK (hotel_nuits BETWEEN 1 AND 30),
    hotel_lien            text NOT NULL DEFAULT '',
    eviter_peages         boolean NOT NULL DEFAULT false,
    eviter_autoroutes     boolean NOT NULL DEFAULT false,
    eviter_ferries        boolean NOT NULL DEFAULT false,
    peage_manuel_cents    integer CHECK (peage_manuel_cents BETWEEN 0 AND 10000000),
    UNIQUE (voyage_id, position)
);

CREATE TABLE voyage_hebergements (
    id        text PRIMARY KEY,
    nom       text NOT NULL,
    categorie text NOT NULL DEFAULT '',
    adresse   text NOT NULL DEFAULT '',
    commune   text NOT NULL DEFAULT '',
    lat       double precision NOT NULL,
    lon       double precision NOT NULL,
    site_web  text NOT NULL DEFAULT '',
    telephone text NOT NULL DEFAULT ''
);
CREATE INDEX voyage_hebergements_pos ON voyage_hebergements (lat, lon);

CREATE TABLE voyage_stations (
    id      bigint PRIMARY KEY,
    adresse text NOT NULL DEFAULT '',
    ville   text NOT NULL DEFAULT '',
    cp      text NOT NULL DEFAULT '',
    lat     double precision NOT NULL,
    lon     double precision NOT NULL,
    gazole  integer, sp95 integer, sp98 integer, e10 integer, e85 integer, gplc integer,
    prix_maj_at timestamptz
);
CREATE INDEX voyage_stations_pos ON voyage_stations (lat, lon);

CREATE TABLE voyage_peage_gares (
    id      bigserial PRIMARY KEY,
    nom     text NOT NULL,
    nom_cle text NOT NULL,
    lat     double precision NOT NULL,
    lon     double precision NOT NULL
);
CREATE INDEX voyage_peage_gares_pos ON voyage_peage_gares (lat, lon);

CREATE TABLE voyage_peage_tarifs (
    reseau      text NOT NULL,
    entree_cle  text NOT NULL,
    sortie_cle  text NOT NULL,
    entree      text NOT NULL,
    sortie      text NOT NULL,
    classe      smallint NOT NULL,
    prix_cents  integer NOT NULL,
    PRIMARY KEY (reseau, entree_cle, sortie_cle, classe)
);

CREATE TABLE voyage_imports (
    source    text PRIMARY KEY CHECK (source IN ('carburants','datatourisme','peages_gares','peages_tarifs')),
    essai_at  timestamptz,
    reussi_at timestamptz,
    lignes    integer NOT NULL DEFAULT 0,
    erreur    text NOT NULL DEFAULT ''
);
