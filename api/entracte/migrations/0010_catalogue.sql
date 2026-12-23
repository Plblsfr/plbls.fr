CREATE TABLE fichiers_episodes (
    fichier_id uuid NOT NULL REFERENCES fichiers(id) ON DELETE CASCADE,
    titre_id uuid NOT NULL REFERENCES titres(id) ON DELETE CASCADE,
    PRIMARY KEY (fichier_id, titre_id)
);

CREATE INDEX fichiers_episodes_titre ON fichiers_episodes (titre_id);

CREATE VIEW fichiers_titres AS
    SELECT id AS fichier_id, titre_id FROM fichiers
    UNION
    SELECT fichier_id, titre_id FROM fichiers_episodes;

CREATE VIEW titres_jumeaux AS
    SELECT t.id AS titre_id, l.titre_id AS jumeau
    FROM titres t
    JOIN LATERAL (
        SELECT f.id FROM fichiers_titres x JOIN fichiers f ON f.id = x.fichier_id
        WHERE x.titre_id = t.id ORDER BY f.taille DESC, f.id LIMIT 1
    ) f ON true
    JOIN fichiers_titres l ON l.fichier_id = f.id AND l.titre_id <> t.id;

ALTER TABLE images ADD COLUMN lu_le timestamptz NOT NULL DEFAULT now();
