CREATE TABLE radar_sens (
    cle text PRIMARY KEY,
    cap double precision
);
UPDATE voyage_imports SET essai_at = essai_at - interval '7 days', reussi_at = reussi_at - interval '7 days' WHERE source = 'radars';
