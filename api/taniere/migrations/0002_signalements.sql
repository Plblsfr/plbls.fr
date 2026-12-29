CREATE TABLE signalements (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    auteur text NOT NULL,
    auteur_nom text NOT NULL,
    cree_a timestamptz NOT NULL DEFAULT now(),
    service text NOT NULL DEFAULT '',
    titre text NOT NULL,
    description text NOT NULL,
    categorie text NOT NULL DEFAULT '',
    plateforme text NOT NULL DEFAULT '',
    technique jsonb NOT NULL DEFAULT '{}',
    logs text NOT NULL DEFAULT '',
    statut text NOT NULL DEFAULT 'new',
    doublon_de uuid REFERENCES signalements (id) ON DELETE SET NULL,
    notes text NOT NULL DEFAULT '',
    reponses jsonb NOT NULL DEFAULT '[]',
    vu boolean NOT NULL DEFAULT false
);

CREATE INDEX signalements_auteur ON signalements (auteur, cree_a DESC);
CREATE INDEX signalements_date ON signalements (cree_a DESC);

CREATE TABLE captures (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    signalement uuid NOT NULL REFERENCES signalements (id) ON DELETE CASCADE,
    cree_a timestamptz NOT NULL DEFAULT now(),
    type text NOT NULL,
    contenu bytea NOT NULL
);

CREATE INDEX captures_signalement ON captures (signalement);
