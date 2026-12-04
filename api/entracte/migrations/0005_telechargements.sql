CREATE TABLE preparations (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    fichier_id uuid NOT NULL REFERENCES fichiers(id) ON DELETE CASCADE,
    palier text NOT NULL,
    audio integer NOT NULL CHECK (audio >= 0),
    copie boolean NOT NULL,
    etat text NOT NULL CHECK (etat IN ('en_file', 'en_cours', 'pret', 'echec')),
    avancement double precision NOT NULL DEFAULT 0,
    taille bigint,
    erreur text,
    source_taille bigint NOT NULL,
    source_modifie_le timestamptz,
    demande_le timestamptz NOT NULL DEFAULT now(),
    utilise_le timestamptz NOT NULL DEFAULT now(),
    UNIQUE (fichier_id, palier, audio, copie)
);

CREATE INDEX preparations_file ON preparations (demande_le) WHERE etat = 'en_file';
