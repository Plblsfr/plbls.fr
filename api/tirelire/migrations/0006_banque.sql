ALTER TABLE comptes DROP CONSTRAINT comptes_sub_banque_iban_key;
ALTER TABLE comptes ADD CONSTRAINT comptes_sub_iban_key UNIQUE (sub, iban);

CREATE TABLE liaisons (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    sub text NOT NULL REFERENCES personnes (sub) ON DELETE CASCADE,
    session text NOT NULL UNIQUE,
    banque text NOT NULL,
    pays text NOT NULL,
    valide_jusqu_au timestamptz NOT NULL,
    etat text NOT NULL DEFAULT 'active' CHECK (etat IN ('active', 'expiree', 'revoquee')),
    synchro_le timestamptz,
    erreur text,
    cree_le timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX liaisons_sub ON liaisons (sub);

CREATE TABLE autorisations (
    etat text PRIMARY KEY,
    sub text NOT NULL REFERENCES personnes (sub) ON DELETE CASCADE,
    banque text NOT NULL,
    pays text NOT NULL,
    expire_le timestamptz NOT NULL
);

ALTER TABLE comptes
    ADD COLUMN liaison_id bigint REFERENCES liaisons (id) ON DELETE SET NULL,
    ADD COLUMN uid text,
    ADD COLUMN nom text NOT NULL DEFAULT '',
    ADD COLUMN synchro_debut date,
    ADD COLUMN synchro_fin date,
    ADD CHECK ((synchro_debut IS NULL) = (synchro_fin IS NULL));

CREATE INDEX comptes_liaison ON comptes (liaison_id) WHERE liaison_id IS NOT NULL;

ALTER TABLE operations
    ALTER COLUMN releve_id DROP NOT NULL,
    ALTER COLUMN rang DROP NOT NULL,
    ALTER COLUMN page DROP NOT NULL,
    ADD COLUMN reference text,
    ADD CHECK ((releve_id IS NULL) = (reference IS NOT NULL)),
    ADD CHECK ((releve_id IS NULL) = (rang IS NULL));

CREATE UNIQUE INDEX operations_compte_reference ON operations (compte_id, reference) WHERE reference IS NOT NULL;

CREATE VIEW couvertures AS
    SELECT sub, debut, date_arrete AS fin FROM releves
    UNION ALL
    SELECT sub, synchro_debut, synchro_fin FROM comptes WHERE synchro_fin IS NOT NULL;
