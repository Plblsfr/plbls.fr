CREATE TABLE marques (
    sub text NOT NULL,
    titre_id uuid NOT NULL REFERENCES titres(id) ON DELETE CASCADE,
    vu boolean NOT NULL,
    marque_le timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (sub, titre_id)
);

CREATE TABLE reprises_retirees (
    sub text NOT NULL,
    titre_id uuid NOT NULL REFERENCES titres(id) ON DELETE CASCADE,
    retire_le timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (sub, titre_id)
);

ALTER TABLE vus ADD COLUMN historique boolean NOT NULL DEFAULT true;
