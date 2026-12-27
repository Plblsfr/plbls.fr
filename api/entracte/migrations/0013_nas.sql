CREATE TABLE nas_mesures (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    recue_le timestamptz NOT NULL DEFAULT now(),
    mesure jsonb NOT NULL
);

CREATE INDEX nas_mesures_recue ON nas_mesures (recue_le);
