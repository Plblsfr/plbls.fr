ALTER TABLE voyage_imports DROP CONSTRAINT voyage_imports_source_check;
ALTER TABLE voyage_imports ADD CONSTRAINT voyage_imports_source_check CHECK (source IN (
    'carburants','datatourisme','peages_gares','peages_tarifs','bison_fute','radars','bornes','parkings'));

CREATE TABLE alerte_secret (
    seul boolean PRIMARY KEY DEFAULT true CHECK (seul),
    valeur  text NOT NULL
);
INSERT INTO alerte_secret (valeur) VALUES (gen_random_uuid()::text || gen_random_uuid()::text);

CREATE TABLE alerte_zones (
    id         text PRIMARY KEY,
    longueur_m integer NOT NULL,
    geometrie  text NOT NULL,
    lat_min    double precision NOT NULL,
    lat_max    double precision NOT NULL,
    lon_min    double precision NOT NULL,
    lon_max    double precision NOT NULL
);
CREATE INDEX alerte_zones_pos ON alerte_zones (lat_min, lon_min);

CREATE TABLE alerte_incidents (
    id         text PRIMARY KEY,
    genre      text NOT NULL,
    titre      text NOT NULL,
    route      text NOT NULL DEFAULT '',
    lat        double precision NOT NULL,
    lon        double precision NOT NULL,
    cap        smallint,
    longueur_m integer,
    debut_at   timestamptz NOT NULL,
    fin_at     timestamptz,
    kmh        smallint,
    geometrie  text
);
CREATE INDEX alerte_incidents_pos ON alerte_incidents (lat, lon);

CREATE TABLE lieux_proches (
    genre   text NOT NULL CHECK (genre IN ('recharge','parking')),
    id      text NOT NULL,
    nom     text NOT NULL,
    adresse text NOT NULL DEFAULT '',
    lat     double precision NOT NULL,
    lon     double precision NOT NULL,
    details jsonb NOT NULL DEFAULT '{}',
    PRIMARY KEY (genre, id)
);
CREATE INDEX lieux_proches_pos ON lieux_proches (genre, lat, lon);
