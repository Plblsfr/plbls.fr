CREATE TABLE dns_enregistrements (
    zone_id TEXT NOT NULL,
    enregistrement_id TEXT NOT NULL,
    nom TEXT NOT NULL,
    type TEXT NOT NULL,
    genre TEXT NOT NULL CHECK (genre IN ('domaine', 'acme')),
    proxied INTEGER NOT NULL CHECK (proxied IN (0, 1)),
    cree_le TEXT NOT NULL,
    modifie_le TEXT NOT NULL,
    PRIMARY KEY (zone_id, enregistrement_id)
) STRICT;

CREATE INDEX dns_enregistrements_nom ON dns_enregistrements (nom);
