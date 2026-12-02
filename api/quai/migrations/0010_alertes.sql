CREATE TABLE alertes_canaux (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nom TEXT NOT NULL UNIQUE,
    genre TEXT NOT NULL CHECK (genre IN ('webhook', 'discord', 'ntfy', 'email', 'estompe_push')),
    active INTEGER NOT NULL CHECK (active IN (0, 1)),
    config TEXT NOT NULL,
    cible TEXT NOT NULL,
    secrets BLOB,
    secrets_poses TEXT NOT NULL DEFAULT '',
    dernier_envoi INTEGER,
    derniere_erreur TEXT,
    cree_le TEXT NOT NULL,
    modifie_le TEXT NOT NULL
) STRICT;

CREATE TABLE alertes_regles (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nom TEXT NOT NULL,
    genre TEXT NOT NULL CHECK (genre IN ('service_down', 'healthcheck_failed', 'disk', 'memory', 'certificate', 'backup_failed', 'probe_down', 'deploy_failed', 'quai_update', 'container_restart')),
    active INTEGER NOT NULL CHECK (active IN (0, 1)),
    severite TEXT NOT NULL CHECK (severite IN ('info', 'warning', 'critical')),
    seuil REAL,
    delai INTEGER NOT NULL DEFAULT 0 CHECK (delai BETWEEN 0 AND 86400),
    service TEXT REFERENCES services (nom) ON DELETE CASCADE,
    retour INTEGER NOT NULL CHECK (retour IN (0, 1)),
    cree_le TEXT NOT NULL,
    modifie_le TEXT NOT NULL
) STRICT;

CREATE TABLE alertes_regles_canaux (
    regle INTEGER NOT NULL REFERENCES alertes_regles (id) ON DELETE CASCADE,
    canal INTEGER NOT NULL REFERENCES alertes_canaux (id) ON DELETE CASCADE,
    PRIMARY KEY (regle, canal)
) STRICT, WITHOUT ROWID;

CREATE INDEX alertes_regles_canaux_canal ON alertes_regles_canaux (canal);

CREATE TABLE alertes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    regle INTEGER REFERENCES alertes_regles (id) ON DELETE SET NULL,
    regle_nom TEXT NOT NULL,
    genre TEXT NOT NULL,
    severite TEXT NOT NULL,
    sujet TEXT NOT NULL,
    service TEXT,
    message TEXT NOT NULL,
    valeur REAL,
    seuil REAL,
    etat TEXT NOT NULL CHECK (etat IN ('firing', 'resolved')),
    debut INTEGER NOT NULL,
    fin INTEGER,
    dernier_le INTEGER NOT NULL,
    occurrences INTEGER NOT NULL DEFAULT 1,
    silencieuse INTEGER NOT NULL CHECK (silencieuse IN (0, 1)),
    accuse_le INTEGER,
    accuse_par TEXT
) STRICT;

CREATE INDEX alertes_etat ON alertes (etat, regle, sujet);
CREATE INDEX alertes_fin ON alertes (fin);

CREATE TABLE alertes_silences (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    regle INTEGER REFERENCES alertes_regles (id) ON DELETE CASCADE,
    service TEXT,
    fin INTEGER NOT NULL,
    motif TEXT,
    cree_par TEXT NOT NULL,
    cree_le INTEGER NOT NULL
) STRICT;

CREATE INDEX alertes_silences_fin ON alertes_silences (fin);

INSERT INTO alertes_regles (nom, genre, active, severite, seuil, delai, retour, cree_le, modifie_le) VALUES
    ('Service tombé ou en boucle de redémarrage', 'service_down', 1, 'critical', NULL, 120, 1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    ('Healthcheck en échec', 'healthcheck_failed', 1, 'warning', NULL, 300, 1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    ('Disque presque plein', 'disk', 1, 'critical', 90, 300, 1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    ('Mémoire saturée', 'memory', 1, 'warning', 90, 300, 1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    ('Certificat bientôt expiré', 'certificate', 1, 'warning', 14, 0, 1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    ('Sauvegarde en échec', 'backup_failed', 1, 'critical', NULL, 0, 0, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    ('Site indisponible', 'probe_down', 1, 'critical', NULL, 0, 1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    ('Déploiement en échec', 'deploy_failed', 1, 'warning', NULL, 0, 0, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    ('Mise à jour de Quai disponible', 'quai_update', 1, 'info', NULL, 0, 0, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    ('Conteneur relancé ou tué faute de mémoire', 'container_restart', 1, 'warning', NULL, 0, 0, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now'));
