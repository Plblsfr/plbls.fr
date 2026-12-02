ALTER TABLE services ADD COLUMN complements TEXT NOT NULL DEFAULT '{}';

CREATE TABLE ressources_adoptees (
    genre TEXT NOT NULL CHECK (genre IN ('volume', 'reseau')),
    nom TEXT NOT NULL,
    adopte_le TEXT NOT NULL,
    sub TEXT NOT NULL,
    par TEXT NOT NULL,
    libere_le TEXT,
    PRIMARY KEY (genre, nom)
) STRICT;

ALTER TABLE deploiements ADD COLUMN genre TEXT NOT NULL DEFAULT 'deploiement' CHECK (genre IN ('deploiement', 'reprise'));
