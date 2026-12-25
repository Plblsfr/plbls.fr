ALTER TABLE partages
    ADD COLUMN compte text,
    ADD COLUMN nom text NOT NULL DEFAULT '';

CREATE INDEX partages_compte ON partages (compte);
CREATE UNIQUE INDEX partages_note_compte ON partages (note_id, compte) WHERE compte IS NOT NULL AND note_id IS NOT NULL;
CREATE UNIQUE INDEX partages_dossier_compte ON partages (dossier_id, compte) WHERE compte IS NOT NULL AND dossier_id IS NOT NULL;

CREATE OR REPLACE FUNCTION acces_dossiers(moi text, courriel text)
RETURNS TABLE (id uuid, rang integer)
LANGUAGE sql STABLE AS $$
    WITH RECURSIVE partages_recus (id, rang, profondeur) AS (
        SELECT d.id, CASE p.role WHEN 'write' THEN 2 ELSE 1 END, 0
        FROM partages p JOIN dossiers d ON d.id = p.dossier_id
        WHERE (p.compte = moi OR (p.compte IS NULL AND p.email = courriel)) AND d.supprime_le IS NULL AND d.proprietaire <> moi
        UNION ALL
        SELECT d.id, r.rang, r.profondeur + 1
        FROM dossiers d JOIN partages_recus r ON d.parent_id = r.id
        WHERE d.supprime_le IS NULL AND r.profondeur < 64
    )
    SELECT d.id, 3 FROM dossiers d WHERE d.proprietaire = moi
    UNION ALL
    SELECT r.id, max(r.rang) FROM partages_recus r GROUP BY r.id
$$;

CREATE OR REPLACE FUNCTION acces_notes(moi text, courriel text)
RETURNS TABLE (id uuid, rang integer)
LANGUAGE sql STABLE AS $$
    SELECT n.id, 3 FROM notes n WHERE n.proprietaire = moi
    UNION ALL
    SELECT x.id, max(x.rang) FROM (
        SELECT n.id, CASE p.role WHEN 'write' THEN 2 ELSE 1 END AS rang
        FROM partages p JOIN notes n ON n.id = p.note_id
        WHERE (p.compte = moi OR (p.compte IS NULL AND p.email = courriel)) AND n.supprime_le IS NULL AND n.proprietaire <> moi
        UNION ALL
        SELECT n.id, a.rang
        FROM acces_dossiers(moi, courriel) a JOIN notes n ON n.dossier_id = a.id
        WHERE a.rang < 3 AND n.supprime_le IS NULL AND n.proprietaire <> moi
    ) x GROUP BY x.id
$$;
