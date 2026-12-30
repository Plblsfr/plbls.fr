CREATE TABLE essais_sauvegarde (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    serveur text NOT NULL,
    source text NOT NULL,
    copie_du timestamptz NOT NULL,
    commence_a timestamptz NOT NULL DEFAULT now(),
    fini_a timestamptz,
    etape text NOT NULL DEFAULT 'preparation',
    erreur text,
    bases jsonb NOT NULL DEFAULT '[]',
    nettoye boolean NOT NULL DEFAULT false
);

CREATE UNIQUE INDEX essais_sauvegarde_un_seul ON essais_sauvegarde ((true)) WHERE fini_a IS NULL;
CREATE INDEX essais_sauvegarde_serveur ON essais_sauvegarde (serveur, commence_a DESC);
