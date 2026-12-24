ALTER TABLE alerte_zones ADD COLUMN cap smallint;
UPDATE voyage_imports SET essai_at = essai_at - interval '7 days', reussi_at = reussi_at - interval '7 days' WHERE source = 'radars';
