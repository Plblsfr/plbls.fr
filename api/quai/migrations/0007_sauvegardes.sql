CREATE TABLE sauvegarde_destination (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    endpoint TEXT NOT NULL,
    region TEXT NOT NULL,
    bucket TEXT NOT NULL,
    prefixe TEXT NOT NULL,
    access_key_id TEXT NOT NULL,
    secret_chiffre BLOB NOT NULL,
    cle_chiffree BLOB NOT NULL,
    empreinte_cle TEXT NOT NULL,
    occupation INTEGER,
    occupation_le TEXT,
    modifie_le TEXT NOT NULL
) STRICT;

CREATE TABLE sauvegarde_cibles (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nom TEXT NOT NULL UNIQUE,
    genre TEXT NOT NULL CHECK (genre IN ('postgres', 'volumes', 'etat')),
    parametres TEXT NOT NULL,
    planification TEXT,
    retention TEXT NOT NULL,
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    cree_le TEXT NOT NULL,
    modifie_le TEXT NOT NULL
) STRICT;

CREATE TABLE sauvegarde_executions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    cible INTEGER REFERENCES sauvegarde_cibles (id) ON DELETE SET NULL,
    nom_cible TEXT NOT NULL,
    genre TEXT NOT NULL CHECK (genre IN ('postgres', 'volumes', 'etat')),
    declenchement TEXT NOT NULL CHECK (declenchement IN ('manuel', 'planifie')),
    sub TEXT,
    nom TEXT,
    debut TEXT NOT NULL,
    fin TEXT,
    resultat TEXT NOT NULL CHECK (resultat IN ('en_cours', 'reussi', 'echec')),
    message TEXT,
    instantane TEXT,
    taille_totale INTEGER,
    taille_envoyee INTEGER,
    supprimes INTEGER,
    liberes INTEGER
) STRICT;

CREATE INDEX sauvegarde_executions_cible ON sauvegarde_executions (nom_cible, id);

CREATE TABLE sauvegarde_execution_elements (
    execution INTEGER NOT NULL REFERENCES sauvegarde_executions (id) ON DELETE CASCADE,
    rang INTEGER NOT NULL,
    nom TEXT NOT NULL,
    genre TEXT NOT NULL CHECK (genre IN ('postgres', 'volume', 'etat')),
    resultat TEXT NOT NULL CHECK (resultat IN ('reussi', 'echec')),
    taille INTEGER,
    taille_envoyee INTEGER,
    blocs_nouveaux INTEGER,
    blocs_reutilises INTEGER,
    duree_ms INTEGER NOT NULL,
    message TEXT,
    PRIMARY KEY (execution, rang)
) STRICT;

CREATE TABLE sauvegarde_instantanes (
    cible TEXT NOT NULL,
    id TEXT NOT NULL,
    date TEXT NOT NULL,
    taille_totale INTEGER NOT NULL,
    taille_envoyee INTEGER NOT NULL,
    elements TEXT NOT NULL,
    verification TEXT NOT NULL DEFAULT 'non_verifie' CHECK (verification IN ('non_verifie', 'verifie', 'echec')),
    verifie_le TEXT,
    message TEXT,
    PRIMARY KEY (cible, id)
) STRICT;

CREATE INDEX sauvegarde_instantanes_id ON sauvegarde_instantanes (id);

CREATE TABLE sauvegarde_restaurations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    cible TEXT NOT NULL,
    instantane TEXT NOT NULL,
    element TEXT NOT NULL,
    genre TEXT NOT NULL CHECK (genre IN ('postgres', 'volume', 'etat')),
    mode TEXT NOT NULL CHECK (mode IN ('origine', 'copie')),
    destination TEXT NOT NULL,
    sub TEXT NOT NULL,
    nom TEXT NOT NULL,
    debut TEXT NOT NULL,
    fin TEXT,
    resultat TEXT NOT NULL CHECK (resultat IN ('en_cours', 'reussi', 'echec')),
    message TEXT
) STRICT;
