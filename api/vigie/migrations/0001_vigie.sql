CREATE TABLE surveillances (
    id              bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    nom             text NOT NULL,
    groupe          text NOT NULL DEFAULT '',
    genre           text NOT NULL CHECK (genre IN ('http', 'tcp')),
    cible           text NOT NULL,
    statut_attendu  integer,
    texte_attendu   text,
    intervalle      integer NOT NULL CHECK (intervalle BETWEEN 30 AND 3600),
    delai           integer NOT NULL CHECK (delai BETWEEN 1 AND 30),
    publique        boolean NOT NULL DEFAULT true,
    active          boolean NOT NULL DEFAULT true,
    en_ligne        boolean,
    depuis          timestamptz,
    echecs          integer NOT NULL DEFAULT 0,
    premier_echec   timestamptz,
    latence         integer,
    erreur          text,
    verifiee_le     timestamptz,
    prochaine_le    timestamptz NOT NULL DEFAULT now(),
    creee_le        timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX surveillances_prochaine ON surveillances (prochaine_le) WHERE active;

CREATE TABLE journees (
    surveillance_id bigint NOT NULL REFERENCES surveillances (id) ON DELETE CASCADE,
    jour            date NOT NULL,
    total           integer NOT NULL,
    reussies        integer NOT NULL,
    latence_somme   bigint NOT NULL,
    PRIMARY KEY (surveillance_id, jour)
);

CREATE TABLE incidents (
    id              bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    surveillance_id bigint NOT NULL REFERENCES surveillances (id) ON DELETE CASCADE,
    debut           timestamptz NOT NULL,
    fin             timestamptz,
    erreur          text NOT NULL
);

CREATE UNIQUE INDEX incidents_en_cours ON incidents (surveillance_id) WHERE fin IS NULL;
CREATE INDEX incidents_debut ON incidents (debut);
