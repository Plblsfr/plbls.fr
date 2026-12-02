ALTER TABLE services ADD COLUMN delai_drainage_s INTEGER NOT NULL DEFAULT 30;

CREATE TABLE deploiements (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    service TEXT NOT NULL,
    image TEXT NOT NULL,
    tag TEXT NOT NULL,
    digest TEXT,
    strategie TEXT NOT NULL CHECK (strategie IN ('bleu-vert', 'recreation')),
    sub TEXT NOT NULL,
    nom TEXT NOT NULL,
    retour_de INTEGER REFERENCES deploiements (id),
    debut TEXT NOT NULL,
    fin TEXT,
    resultat TEXT NOT NULL CHECK (resultat IN ('en_cours', 'reussi', 'echec', 'annule')),
    message TEXT,
    bascule INTEGER NOT NULL DEFAULT 0 CHECK (bascule IN (0, 1))
) STRICT;

CREATE INDEX deploiements_service ON deploiements (service, id);

CREATE TABLE deploiement_evenements (
    deploiement INTEGER NOT NULL REFERENCES deploiements (id) ON DELETE CASCADE,
    seq INTEGER NOT NULL,
    le TEXT NOT NULL,
    genre TEXT NOT NULL CHECK (genre IN ('step', 'health', 'log', 'result')),
    donnees TEXT NOT NULL,
    PRIMARY KEY (deploiement, seq)
) STRICT;
