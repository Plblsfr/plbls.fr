CREATE TABLE mesures (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    recue_le timestamptz NOT NULL DEFAULT now(),
    mesure jsonb NOT NULL
);

CREATE INDEX mesures_recue ON mesures (recue_le);
