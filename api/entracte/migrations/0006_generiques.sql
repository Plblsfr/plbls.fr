CREATE TABLE empreintes_fin (
    fichier_id uuid PRIMARY KEY REFERENCES fichiers(id) ON DELETE CASCADE,
    taille bigint NOT NULL,
    modifie_le timestamptz,
    debut double precision NOT NULL,
    points bytea NOT NULL,
    cree_le timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE generiques (
    titre_id uuid PRIMARY KEY REFERENCES titres(id) ON DELETE CASCADE,
    fichier_id uuid NOT NULL REFERENCES fichiers(id) ON DELETE CASCADE,
    debut double precision NOT NULL,
    fin double precision NOT NULL,
    CHECK (debut >= 0 AND fin > debut)
);

CREATE INDEX generiques_fichier ON generiques (fichier_id);

DELETE FROM intros_saisons WHERE etat IN ('trouvee', 'rien');
