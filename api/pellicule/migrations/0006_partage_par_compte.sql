ALTER TABLE album_partages
    ADD COLUMN compte text,
    ADD COLUMN nom text NOT NULL DEFAULT '',
    ADD COLUMN proprietaire_nom text NOT NULL DEFAULT '';

CREATE INDEX album_partages_compte ON album_partages (compte);
CREATE UNIQUE INDEX album_partages_album_compte ON album_partages (album_id, compte) WHERE compte IS NOT NULL;
