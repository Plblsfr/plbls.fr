CREATE TABLE mises_a_jour (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    de TEXT NOT NULL,
    vers TEXT NOT NULL,
    sub TEXT NOT NULL,
    nom TEXT NOT NULL,
    debut TEXT NOT NULL,
    fin TEXT,
    etat TEXT NOT NULL,
    etape TEXT,
    proxy TEXT,
    message TEXT,
    copie_etat TEXT
);
