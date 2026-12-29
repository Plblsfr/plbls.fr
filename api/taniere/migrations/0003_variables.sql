CREATE TABLE variables_reglages (
    cle text PRIMARY KEY,
    valeur jsonb NOT NULL
);

ALTER TABLE deploiements ADD COLUMN partiel boolean NOT NULL DEFAULT false;
