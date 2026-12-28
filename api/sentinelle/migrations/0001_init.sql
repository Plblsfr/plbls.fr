CREATE TABLE lignes (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    le timestamptz NOT NULL,
    source text NOT NULL,
    niveau text NOT NULL,
    cible text NOT NULL,
    message text NOT NULL,
    requete text,
    methode text,
    chemin text,
    route text,
    statut smallint,
    duree_ms real,
    ip text,
    agent text,
    compte text,
    details jsonb
);

CREATE INDEX lignes_le ON lignes (le DESC, id DESC);
CREATE INDEX lignes_graves ON lignes (le DESC, id DESC) WHERE niveau IN ('WARN', 'ERROR');
CREATE INDEX lignes_requete ON lignes (requete);
CREATE INDEX lignes_ip ON lignes (ip, le DESC);
CREATE INDEX lignes_compte ON lignes (compte, le DESC);

CREATE TABLE anomalies (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    regle text NOT NULL,
    sujet text NOT NULL,
    debut timestamptz NOT NULL,
    derniere timestamptz NOT NULL,
    nombre bigint NOT NULL
);

CREATE INDEX anomalies_derniere ON anomalies (derniere DESC);
