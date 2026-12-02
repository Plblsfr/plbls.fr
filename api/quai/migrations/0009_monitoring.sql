CREATE TABLE metriques_minute (
    cible TEXT NOT NULL,
    serie TEXT NOT NULL,
    debut INTEGER NOT NULL,
    moyenne REAL NOT NULL,
    maximum REAL NOT NULL,
    n INTEGER NOT NULL,
    PRIMARY KEY (cible, serie, debut)
) STRICT, WITHOUT ROWID;

CREATE INDEX metriques_minute_debut ON metriques_minute (debut);

CREATE TABLE metriques_heure (
    cible TEXT NOT NULL,
    serie TEXT NOT NULL,
    debut INTEGER NOT NULL,
    moyenne REAL NOT NULL,
    maximum REAL NOT NULL,
    n INTEGER NOT NULL,
    PRIMARY KEY (cible, serie, debut)
) STRICT, WITHOUT ROWID;

CREATE INDEX metriques_heure_debut ON metriques_heure (debut);

CREATE TABLE surveillance_evenements (
    id INTEGER PRIMARY KEY,
    le INTEGER NOT NULL,
    genre TEXT NOT NULL,
    cible TEXT NOT NULL,
    conteneur TEXT,
    mesure TEXT,
    valeur REAL,
    seuil REAL,
    message TEXT NOT NULL
) STRICT;

CREATE INDEX surveillance_evenements_cible ON surveillance_evenements (cible, le);
CREATE INDEX surveillance_evenements_le ON surveillance_evenements (le);
