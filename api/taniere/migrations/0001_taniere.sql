CREATE TABLE deploiements (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    lance_a timestamptz NOT NULL DEFAULT now(),
    fini_a timestamptz,
    par text NOT NULL,
    etapes jsonb NOT NULL,
    resultat jsonb
);
