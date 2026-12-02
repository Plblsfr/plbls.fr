CREATE TABLE registre (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    hote TEXT NOT NULL,
    organisation TEXT NOT NULL,
    utilisateur TEXT NOT NULL,
    jeton BLOB NOT NULL,
    modifie_le TEXT NOT NULL,
    sub TEXT NOT NULL,
    nom TEXT NOT NULL,
    verifie_le TEXT NOT NULL
) STRICT;
