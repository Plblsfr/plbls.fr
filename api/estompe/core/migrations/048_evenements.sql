CREATE TABLE evenements (
    id         uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    decor      text NOT NULL,
    nom        text NOT NULL DEFAULT '',
    debut      date NOT NULL,
    fin        date NOT NULL,
    actif      boolean NOT NULL DEFAULT false,
    surtitre   text NOT NULL DEFAULT '',
    message    text NOT NULL DEFAULT '',
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    CHECK (fin >= debut)
);
CREATE INDEX evenements_actifs ON evenements (fin) WHERE actif;

INSERT INTO evenements (decor, nom, debut, fin, actif) VALUES ('noel', 'Noël 2026', '2026-12-01', '2027-01-06', false);
