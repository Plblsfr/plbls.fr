CREATE TABLE activite (
    sub text PRIMARY KEY,
    nom text NOT NULL DEFAULT '',
    premiere_le timestamptz NOT NULL DEFAULT now(),
    derniere_le timestamptz NOT NULL DEFAULT now(),
    requetes bigint NOT NULL DEFAULT 0,
    lectures bigint NOT NULL DEFAULT 0,
    telechargements bigint NOT NULL DEFAULT 0
);

CREATE INDEX activite_derniere ON activite (derniere_le);

ALTER TABLE preparations ADD COLUMN demandeur text;

CREATE INDEX preparations_demandeur ON preparations (demandeur, demande_le);
