ALTER TABLE voyage_imports DROP CONSTRAINT voyage_imports_source_check;
ALTER TABLE voyage_imports ADD CONSTRAINT voyage_imports_source_check CHECK (source IN (
    'carburants','datatourisme','peages_gares','peages_tarifs','bison_fute','radars','bornes','parkings','enseignes'));

CREATE TABLE station_enseignes (
    id  bigint PRIMARY KEY,
    nom text NOT NULL
);
ALTER TABLE voyage_stations ADD COLUMN majs jsonb NOT NULL DEFAULT '{}';
UPDATE voyage_imports SET essai_at = essai_at - interval '1 day', reussi_at = reussi_at - interval '1 day' WHERE source = 'carburants';
