CREATE TABLE bannis (
    adresse text PRIMARY KEY,
    raison text NOT NULL,
    par text NOT NULL,
    le timestamptz NOT NULL DEFAULT now(),
    retire boolean NOT NULL DEFAULT false,
    regle text,
    vps boolean NOT NULL DEFAULT false,
    echec text NOT NULL DEFAULT ''
);
