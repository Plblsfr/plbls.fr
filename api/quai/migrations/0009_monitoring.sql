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

CREATE TABLE journaux_lignes (
    id INTEGER PRIMARY KEY,
    service TEXT NOT NULL,
    conteneur TEXT NOT NULL,
    nom TEXT NOT NULL,
    t INTEGER NOT NULL,
    flux TEXT NOT NULL CHECK (flux IN ('stdout', 'stderr')),
    niveau INTEGER CHECK (niveau BETWEEN 1 AND 5),
    texte TEXT NOT NULL
) STRICT;

CREATE INDEX journaux_lignes_service_t ON journaux_lignes (service, t);
CREATE INDEX journaux_lignes_t ON journaux_lignes (t);

CREATE VIRTUAL TABLE journaux_fts USING fts5 (
    texte,
    content = 'journaux_lignes',
    content_rowid = 'id',
    tokenize = 'trigram'
);

CREATE TRIGGER journaux_lignes_ajout AFTER INSERT ON journaux_lignes BEGIN
    INSERT INTO journaux_fts (rowid, texte) VALUES (new.id, new.texte);
END;

CREATE TRIGGER journaux_lignes_retrait AFTER DELETE ON journaux_lignes BEGIN
    INSERT INTO journaux_fts (journaux_fts, rowid, texte) VALUES ('delete', old.id, old.texte);
END;

CREATE TABLE journaux_curseurs (
    conteneur TEXT PRIMARY KEY,
    service TEXT NOT NULL,
    t INTEGER NOT NULL,
    n INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE journaux_retention (
    service TEXT PRIMARY KEY REFERENCES services (nom) ON DELETE CASCADE,
    lignes_max INTEGER,
    jours INTEGER
) STRICT, WITHOUT ROWID;

CREATE TABLE sondes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    url TEXT NOT NULL UNIQUE,
    methode TEXT NOT NULL CHECK (methode IN ('GET', 'HEAD')),
    attendu TEXT NOT NULL,
    delai_ms INTEGER NOT NULL,
    intervalle INTEGER NOT NULL CHECK (intervalle >= 30),
    mot_cle TEXT,
    echecs_max INTEGER NOT NULL CHECK (echecs_max >= 1),
    active INTEGER NOT NULL CHECK (active IN (0, 1)),
    service TEXT REFERENCES services (nom) ON DELETE SET NULL,
    cree_le TEXT NOT NULL,
    modifie_le TEXT NOT NULL,
    etat TEXT NOT NULL DEFAULT 'unknown' CHECK (etat IN ('unknown', 'up', 'down')),
    echecs INTEGER NOT NULL DEFAULT 0,
    dernier_le INTEGER,
    cert_expire INTEGER,
    cert_alerte INTEGER NOT NULL DEFAULT 0
) STRICT;

CREATE TABLE sondes_resultats (
    sonde INTEGER NOT NULL REFERENCES sondes (id) ON DELETE CASCADE,
    le INTEGER NOT NULL,
    ok INTEGER NOT NULL CHECK (ok IN (0, 1)),
    code INTEGER,
    duree_ms INTEGER NOT NULL,
    erreur TEXT,
    PRIMARY KEY (sonde, le)
) STRICT, WITHOUT ROWID;

CREATE INDEX sondes_resultats_le ON sondes_resultats (le);

CREATE TABLE sondes_heures (
    sonde INTEGER NOT NULL REFERENCES sondes (id) ON DELETE CASCADE,
    debut INTEGER NOT NULL,
    total INTEGER NOT NULL,
    ok INTEGER NOT NULL,
    duree_ms INTEGER NOT NULL,
    PRIMARY KEY (sonde, debut)
) STRICT, WITHOUT ROWID;

CREATE INDEX sondes_heures_debut ON sondes_heures (debut);
