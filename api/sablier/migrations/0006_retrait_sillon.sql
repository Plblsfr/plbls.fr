CREATE TEMPORARY TABLE trophees_sillon ON COMMIT DROP AS
    SELECT id FROM trophees WHERE stat LIKE 'sillon.%' OR stat = 'streak.sillon';

DELETE FROM deblocages WHERE trophee IN (SELECT id FROM trophees_sillon);
DELETE FROM partages_trophees WHERE trophee IN (SELECT id FROM trophees_sillon);
DELETE FROM trophees WHERE id IN (SELECT id FROM trophees_sillon);
DELETE FROM partages_stats WHERE stat LIKE 'sillon.%' OR stat = 'streak.sillon';

UPDATE trophees t SET ordre = r.rang
FROM (SELECT id, row_number() OVER (ORDER BY ordre, id)::integer AS rang FROM trophees) r
WHERE t.id = r.id;
