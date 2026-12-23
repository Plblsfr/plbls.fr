ALTER TABLE images ADD COLUMN lu_le timestamptz NOT NULL DEFAULT now();
