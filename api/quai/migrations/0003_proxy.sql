CREATE TABLE routes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    domaine TEXT NOT NULL,
    prefixe TEXT NOT NULL DEFAULT '',
    service TEXT NOT NULL REFERENCES services (nom) ON DELETE CASCADE,
    port INTEGER NOT NULL CHECK (port BETWEEN 1 AND 65535),
    corps_max INTEGER NOT NULL CHECK (corps_max > 0),
    delai_connexion_s INTEGER NOT NULL CHECK (delai_connexion_s > 0),
    delai_lecture_s INTEGER NOT NULL CHECK (delai_lecture_s > 0),
    websockets INTEGER NOT NULL CHECK (websockets IN (0, 1)),
    cree_le TEXT NOT NULL,
    modifie_le TEXT NOT NULL,
    UNIQUE (domaine, prefixe)
) STRICT;

CREATE INDEX routes_service ON routes (service);

CREATE TABLE cibles (
    service TEXT PRIMARY KEY NOT NULL REFERENCES services (nom) ON DELETE CASCADE,
    adresse TEXT NOT NULL,
    modifie_le TEXT NOT NULL
) STRICT;

CREATE TABLE certificats (
    domaine TEXT PRIMARY KEY NOT NULL,
    chiffre BLOB NOT NULL,
    expire_le TEXT NOT NULL,
    emis_le TEXT NOT NULL
) STRICT;

CREATE TABLE acme_comptes (
    annuaire TEXT PRIMARY KEY NOT NULL,
    chiffre BLOB NOT NULL,
    cree_le TEXT NOT NULL
) STRICT;
