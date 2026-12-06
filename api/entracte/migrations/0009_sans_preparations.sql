DROP TABLE preparations;

CREATE TABLE telechargements (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    sub text NOT NULL,
    titre_id uuid NOT NULL,
    taille bigint NOT NULL,
    demande_le timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX telechargements_sub ON telechargements (sub, demande_le);
CREATE INDEX telechargements_demande ON telechargements (demande_le);
