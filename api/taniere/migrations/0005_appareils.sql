CREATE TABLE appareils (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    sub text NOT NULL,
    nom text NOT NULL,
    cle bytea NOT NULL,
    cree_a timestamptz NOT NULL DEFAULT now(),
    utilise_a timestamptz
);

CREATE INDEX appareils_sub ON appareils (sub);
