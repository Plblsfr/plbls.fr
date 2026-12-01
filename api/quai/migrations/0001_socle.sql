CREATE TABLE services (
    nom TEXT PRIMARY KEY NOT NULL,
    image TEXT NOT NULL,
    tag TEXT NOT NULL,
    commande TEXT,
    variables TEXT NOT NULL DEFAULT '{}',
    volumes TEXT NOT NULL DEFAULT '[]',
    reseaux TEXT NOT NULL DEFAULT '[]',
    ports TEXT NOT NULL DEFAULT '[]',
    healthcheck TEXT,
    strategie TEXT NOT NULL CHECK (strategie IN ('bleu-vert', 'recreation')),
    redemarrage TEXT NOT NULL CHECK (redemarrage IN ('no', 'always', 'unless-stopped', 'on-failure')),
    delai_arret_s INTEGER NOT NULL DEFAULT 10,
    etat_voulu TEXT NOT NULL DEFAULT 'arrete' CHECK (etat_voulu IN ('demarre', 'arrete')),
    cree_le TEXT NOT NULL,
    modifie_le TEXT NOT NULL
) STRICT;

CREATE TABLE journal (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    le TEXT NOT NULL,
    sub TEXT NOT NULL,
    nom TEXT NOT NULL,
    action TEXT NOT NULL,
    cible TEXT NOT NULL,
    details TEXT NOT NULL DEFAULT '{}',
    resultat TEXT NOT NULL CHECK (resultat IN ('ok', 'echec')),
    message TEXT
) STRICT;

CREATE INDEX journal_cible ON journal (cible, id);
