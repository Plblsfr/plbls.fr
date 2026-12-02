CREATE TABLE coffre (
    portee TEXT NOT NULL,
    cle TEXT NOT NULL,
    valeur TEXT,
    chiffre BLOB,
    secret INTEGER NOT NULL CHECK (secret IN (0, 1)),
    injection TEXT NOT NULL DEFAULT 'env' CHECK (injection IN ('env', 'fichier')),
    description TEXT NOT NULL DEFAULT '',
    cree_le TEXT NOT NULL,
    modifie_le TEXT NOT NULL,
    tourne_le TEXT,
    PRIMARY KEY (portee, cle),
    CHECK ((secret = 1 AND valeur IS NULL AND chiffre IS NOT NULL) OR (secret = 0 AND valeur IS NOT NULL AND chiffre IS NULL))
) STRICT;

CREATE TABLE heritages (
    service TEXT NOT NULL,
    cle TEXT NOT NULL,
    PRIMARY KEY (service, cle)
) STRICT;

CREATE TABLE brouillons (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    sub TEXT NOT NULL,
    operation TEXT NOT NULL,
    valeur BLOB,
    cree_le TEXT NOT NULL
) STRICT;

CREATE INDEX brouillons_sub ON brouillons (sub, id);
